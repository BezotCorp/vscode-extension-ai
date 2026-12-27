pub(crate) struct TcpListener;

impl TcpListener {
    pub(crate) const CONTENT: &'static str = r#"type TcpConnection = [Socket, string, number];

class TcpListener {
  private readonly pending: TcpConnection[] = [];

  private readonly waiters: Array<{
    resolve: (connection: TcpConnection) => void;
    reject: (error: Error) => void;
  }> = [];

  private constructor(private readonly server: Server) {
    this.server.on("connection", (socket) => {
      const host = socket.remoteAddress;
      const port = socket.remotePort;
      const waiter = this.waiters.shift();

      if (host === undefined || port === undefined) {
        socket.destroy();
        waiter?.reject(
          new Error("TCP peer address is unavailable"),
        );

        return;
      }

      const connection: TcpConnection = [socket, host, port];

      if (waiter === undefined) {
        this.pending.push(connection);
      } else {
        waiter.resolve(connection);
      }
    });
  }

  public static async bind(
    address: { host: string; port: number },
  ): Promise<TcpListener> {
    const server = createServer();
    const listener = new TcpListener(server);

    return await new Promise((resolve, reject) => {
      server.once("error", reject);

      server.listen(address, () => {
        server.removeListener("error", reject);
        resolve(listener);
      });
    });
  }

  public localAddr(): { host: string; port: number } {
    const address = this.server.address();

    if (address === null || typeof address === "string") {
      throw new Error("TCP listener has no IP socket address");
    }

    return { host: address.address, port: address.port };
  }

  public async accept(): Promise<TcpConnection> {
    const pending = this.pending.shift();

    if (pending !== undefined) {
      return pending;
    }

    return await new Promise((resolve, reject) => {
      this.waiters.push({ resolve, reject });
    });
  }
}

"#;
}
