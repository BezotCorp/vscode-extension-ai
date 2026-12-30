pub(crate) struct SocketReader;

impl SocketReader {
    pub(crate) const CONTENT: &'static str = r#"/*
 * Buffers a socket permanently so no byte is lost between two reads.
 */
class SocketReader {
  private buffer: Buffer = Buffer.alloc(0);
  private ended = false;
  private failure: Error | null = null;
  private wake: (() => void) | null = null;

  public constructor(socket: Socket) {
    socket.on("data", (chunk: Buffer) => {
      this.buffer = Buffer.concat([this.buffer, chunk]);
      this.notify();
    });

    socket.on("end", () => {
      this.ended = true;
      this.notify();
    });

    socket.on("close", () => {
      this.ended = true;
      this.notify();
    });

    socket.on("error", (error: Error) => {
      this.failure = error;
      this.notify();
    });
  }

  public async read(count: number): Promise<Buffer | null> {
    while (this.buffer.length < count) {
      if (!(await this.waitForData())) {
        return null;
      }
    }

    const result = Buffer.from(this.buffer.subarray(0, count));
    this.buffer = this.buffer.subarray(count);

    return result;
  }

  public async readUntil(
    delimiter: string,
  ): Promise<Buffer> {
    for (;;) {
      const index = this.buffer.indexOf(delimiter);

      if (index >= 0) {
        const head = Buffer.from(
          this.buffer.subarray(0, index),
        );
        this.buffer = this.buffer.subarray(
          index + delimiter.length,
        );

        return head;
      }

      if (!(await this.waitForData())) {
        throw new Error(
          "connection closed during WebSocket handshake",
        );
      }
    }
  }

  private notify(): void {
    const wake = this.wake;
    this.wake = null;
    wake?.();
  }

  private async waitForData(): Promise<boolean> {
    if (this.failure !== null) {
      throw this.failure;
    }

    if (this.ended) {
      return false;
    }

    await new Promise<void>((resolve) => {
      this.wake = resolve;
    });

    if (this.failure !== null) {
      throw this.failure;
    }

    return true;
  }
}

"#;
}
