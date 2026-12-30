pub(crate) struct NodeWebSocketDeclarations;

impl NodeWebSocketDeclarations {
    pub(crate) const CONTENT: &'static str = r#"export class NodeWebSocketConfig {
  public max_message_size: bigint | null = null;
  public max_frame_size: bigint | null = null;

  public static default(): NodeWebSocketConfig {
    return new NodeWebSocketConfig();
  }

  public maxMessageSize(
    value: bigint | null,
  ): NodeWebSocketConfig {
    this.max_message_size = value;

    return this;
  }

  public maxFrameSize(
    value: bigint | null,
  ): NodeWebSocketConfig {
    this.max_frame_size = value;

    return this;
  }
}

export type NodeWebSocketMessage =
  | { Text: string }
  | { Binary: Uint8Array }
  | { Ping: Uint8Array }
  | { Pong: Uint8Array }
  | { Close: Uint8Array | null }
  | { Frame: Uint8Array };

"#;
}
