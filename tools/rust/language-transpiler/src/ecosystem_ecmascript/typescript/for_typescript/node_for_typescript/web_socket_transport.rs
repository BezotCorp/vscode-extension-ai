pub(crate) struct WebSocketTransport;

impl WebSocketTransport {
    pub(crate) const CONTENT: &'static str = r#"class WebSocketTransport {
  public constructor(
    private readonly socket: Socket,
    private readonly reader: SocketReader,
    private readonly maxFrameSize: () => bigint | null,
    private readonly maxMessageSize: () => bigint | null,
  ) {}

  public end(): void {
    this.socket.end();
  }

  public async readFrame(): Promise<{
    opcode: number;
    payload: Buffer;
  } | null> {
    const header = await this.reader.read(2);

    if (header === null) {
      return null;
    }

    const opcode = header[0] & 0x0f;
    const masked = (header[1] & 0x80) !== 0;
    let length = BigInt(header[1] & 0x7f);

    if (length === 126n) {
      const extended = await this.require(2, "frame length");
      length = BigInt(extended.readUInt16BE(0));
    } else if (length === 127n) {
      const extended = await this.require(8, "frame length");
      length = extended.readBigUInt64BE(0);
    }

    const limit = [
      this.maxFrameSize(),
      this.maxMessageSize(),
    ];

    for (const maximum of limit) {
      if (maximum !== null && length > maximum) {
        throw new Error(
          "WebSocket frame exceeds configured maximum",
        );
      }
    }

    if (length > BigInt(Number.MAX_SAFE_INTEGER)) {
      throw new Error("WebSocket frame is too large");
    }

    if (!masked) {
      throw new Error("client WebSocket frames must be masked");
    }

    const mask = await this.require(4, "frame mask");
    const payload = await this.require(
      Number(length),
      "frame payload",
    );

    for (let index = 0; index < payload.length; index += 1) {
      payload[index] ^= mask[index % 4];
    }

    return { opcode, payload };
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

  public async writeFrame(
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
