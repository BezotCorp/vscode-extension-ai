pub(crate) struct TcpListener;

impl TcpListener {
    pub(crate) const CONTENT: &'static str = r#"type TcpConnection = [Socket, string, number];

/* Connections held while nobody accepts them, like a listen backlog. */
const MAX_PENDING_CONNECTIONS = 128;

class TcpListener {
  private readonly pending: TcpConnection[] = [];

  private readonly waiters: Array<{
    resolve: (connection: TcpConnection) => void;
    reject: (error: Error) => void;
  }> = [];

  private failure: Error | null = null;

  private constructor(private readonly server: Server) {
    this.server.on("connection", (socket) => {
      /* A reset before anyone reads must not take the process down. */
      socket.on("error", () => {});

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
        if (this.pending.length >= MAX_PENDING_CONNECTIONS) {
          socket.destroy();

          return;
        }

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
        server.on("error", (error) => listener.fail(error));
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

    if (this.failure !== null) {
      throw this.failure;
    }

    return await new Promise((resolve, reject) => {
      this.waiters.push({ resolve, reject });
    });
  }

  private fail(error: Error): void {
    this.failure = error;

    for (const waiter of this.waiters.splice(0)) {
      waiter.reject(error);
    }
  }
}

"#;
}
