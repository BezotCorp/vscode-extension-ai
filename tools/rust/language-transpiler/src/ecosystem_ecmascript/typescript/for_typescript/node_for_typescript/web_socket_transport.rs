pub(crate) struct WebSocketTransport;

impl WebSocketTransport {
    pub(crate) const CONTENT: &'static str = r#"const CLOSE_GRACE_MILLISECONDS = 5_000;

class WebSocketProtocolError extends Error {
  public constructor(
    public readonly closeCode: number,
    message: string,
  ) {
    super(message);
  }
}

type WebSocketFrame = {
  fin: boolean;
  opcode: number;
  payload: Buffer;
};

/* RFC 6455 framing for the server side of one connection. */
class WebSocketTransport {
  private fragments: Buffer[] = [];
  private fragmentedOpcode: number | null = null;
  private fragmentedLength = 0n;
  private closeSent = false;
  private finished = false;

  public constructor(
    private readonly socket: Socket,
    private readonly reader: SocketReader,
    private readonly maxFrameSize: () => bigint | null,
    private readonly maxMessageSize: () => bigint | null,
  ) {}

  /* A whole message or control frame; null once the connection is over. */
  public async readMessage(): Promise<{
    opcode: number;
    payload: Buffer;
  } | null> {
    if (this.finished) {
      return null;
    }

    try {
      for (;;) {
        const frame = await this.readFrame();

        if (frame.opcode === 0x8) {
          await this.answerClose(frame.payload);

          return frame;
        }

        if (frame.opcode >= 0x8) {
          return frame;
        }

        const message = this.assemble(frame);

        if (message !== null) {
          return message;
        }
      }
    } catch (error) {
      await this.abort(error);

      throw error;
    }
  }

  public async writeMessage(
    opcode: number,
    payload: Buffer,
  ): Promise<void> {
    if (this.closeSent || this.finished) {
      throw new Error("WebSocket connection is closed");
    }

    if (opcode >= 0x8 && payload.length > 125) {
      throw new Error("WebSocket control payload is too large");
    }

    if (opcode === 0x8) {
      this.closeSent = true;
    }

    await this.writeFrame(opcode, payload);

    if (opcode === 0x8) {
      this.release();
    }
  }

  /* Closing an already closed connection is not an error. */
  public async close(payload: Buffer): Promise<void> {
    if (!this.closeSent && !this.finished) {
      await this.writeMessage(0x8, payload);
    }
  }

  private async answerClose(payload: Buffer): Promise<void> {
    if (payload.length === 1) {
      throw new WebSocketProtocolError(1002, "invalid WebSocket close frame");
    }

    if (payload.length >= 2) {
      const code = payload.readUInt16BE(0);

      if (
        !(
          (code >= 1000 && code <= 1003) ||
          (code >= 1007 && code <= 1014) ||
          (code >= 3000 && code <= 4999)
        )
      ) {
        throw new WebSocketProtocolError(1002, "invalid WebSocket close code");
      }

      this.decodeText(payload.subarray(2));
    }

    try {
      await this.close(Buffer.from(payload.subarray(0, 2)));
    } catch {
      /* The peer may already have dropped the connection. */
    }

    this.finished = true;
  }

  private assemble(frame: WebSocketFrame): {
    opcode: number;
    payload: Buffer;
  } | null {
    if ((frame.opcode === 0x0) !== (this.fragmentedOpcode !== null)) {
      throw new WebSocketProtocolError(1002, "unexpected WebSocket continuation");
    }

    const opcode = this.fragmentedOpcode ?? frame.opcode;

    if (!frame.fin) {
      this.fragmentedOpcode = opcode;
      this.fragmentedLength += BigInt(frame.payload.length);

      if (frame.payload.length > 0) {
        this.fragments.push(frame.payload);
      }

      return null;
    }

    const payload = this.fragments.length === 0
      ? frame.payload
      : Buffer.concat([...this.fragments, frame.payload]);

    this.fragments = [];
    this.fragmentedOpcode = null;
    this.fragmentedLength = 0n;

    if (opcode === 0x1) {
      this.decodeText(payload);
    }

    return { opcode, payload };
  }

  private decodeText(payload: Buffer): void {
    try {
      new TextDecoder("utf-8", { fatal: true }).decode(payload);
    } catch {
      throw new WebSocketProtocolError(1007, "invalid UTF-8 in WebSocket text");
    }
  }

  private async readFrame(): Promise<WebSocketFrame> {
    const header = await this.require(2, "frame header");
    const fin = (header[0] & 0x80) !== 0;
    const opcode = header[0] & 0x0f;
    const masked = (header[1] & 0x80) !== 0;
    let length = BigInt(header[1] & 0x7f);

    if ((header[0] & 0x70) !== 0) {
      throw new WebSocketProtocolError(1002, "reserved WebSocket bits are set");
    }

    if (![0x0, 0x1, 0x2, 0x8, 0x9, 0xa].includes(opcode)) {
      throw new WebSocketProtocolError(1002, "reserved WebSocket opcode");
    }

    if (opcode >= 0x8 && (!fin || length > 125n)) {
      throw new WebSocketProtocolError(1002, "invalid WebSocket control frame");
    }

    if (length === 126n) {
      const extended = await this.require(2, "frame length");
      length = BigInt(extended.readUInt16BE(0));
    } else if (length === 127n) {
      const extended = await this.require(8, "frame length");
      length = extended.readBigUInt64BE(0);
    }

    if (opcode < 0x8) {
      this.ensureSize(length, this.maxFrameSize());
      this.ensureSize(this.fragmentedLength + length, this.maxMessageSize());
    }

    if (length > BigInt(Number.MAX_SAFE_INTEGER)) {
      throw new WebSocketProtocolError(1009, "WebSocket frame is too large");
    }

    if (!masked) {
      throw new WebSocketProtocolError(1002, "client WebSocket frames must be masked");
    }

    const mask = await this.require(4, "frame mask");
    const payload = await this.require(
      Number(length),
      "frame payload",
    );

    for (let index = 0; index < payload.length; index += 1) {
      payload[index] ^= mask[index % 4];
    }

    return { fin, opcode, payload };
  }

  private ensureSize(actual: bigint, maximum: bigint | null): void {
    if (maximum !== null && actual > maximum) {
      throw new WebSocketProtocolError(
        1009,
        "WebSocket message exceeds configured maximum",
      );
    }
  }

  /* Tells the peer why, when the protocol has a code for it, then lets go. */
  private async abort(error: unknown): Promise<void> {
    this.fragments = [];

    if (error instanceof WebSocketProtocolError && !this.closeSent) {
      const code = Buffer.alloc(2);
      code.writeUInt16BE(error.closeCode, 0);

      try {
        this.closeSent = true;
        await this.writeFrame(0x8, code);
      } catch {
        /* The original failure is the one to report. */
      }
    }

    this.finished = true;
    this.release();
  }

  /* A peer that never finishes closing must not keep the socket. */
  private release(): void {
    this.socket.end();
    setTimeout(() => this.socket.destroy(), CLOSE_GRACE_MILLISECONDS).unref();
  }

  private async require(
    count: number,
    what: string,
  ): Promise<Buffer> {
    const value = await this.reader.read(count);

    if (value === null) {
      throw new Error(`unexpected EOF in ${what}`);
    }

    return value;
  }

  private async writeFrame(
    opcode: number,
    payload: Buffer,
  ): Promise<void> {
    let header: Buffer;

    if (payload.length < 126) {
      header = Buffer.from([0x80 | opcode, payload.length]);
    } else if (payload.length <= 0xffff) {
      header = Buffer.alloc(4);
      header[0] = 0x80 | opcode;
      header[1] = 126;
      header.writeUInt16BE(payload.length, 2);
    } else {
      header = Buffer.alloc(10);
      header[0] = 0x80 | opcode;
      header[1] = 127;
      header.writeBigUInt64BE(BigInt(payload.length), 2);
    }

    await new Promise<void>((resolve, reject) => {
      this.socket.write(
        Buffer.concat([header, payload]),
        (error) => {
          if (error === undefined || error === null) {
            resolve();
          } else {
            reject(error);
          }
        },
      );
    });
  }
}

"#;
}
