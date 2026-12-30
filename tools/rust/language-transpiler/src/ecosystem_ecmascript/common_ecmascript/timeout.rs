pub(crate) struct Timeout;

impl Timeout {
    pub(crate) const CONTENT: &'static str = r#"async function withTimeout<T>(
  milliseconds: number,
  operation: Promise<T>,
): Promise<T> {
  return await new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      reject(new Error("operation timed out"));
    }, milliseconds);

    operation.then(
      (value) => {
        clearTimeout(timer);
        resolve(value);
      },
      (error) => {
        clearTimeout(timer);
        reject(error);
      },
    );
  });
}

"#;
}
