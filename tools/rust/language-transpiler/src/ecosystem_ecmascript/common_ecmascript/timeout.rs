pub(crate) struct Timeout;

impl Timeout {
    pub(crate) const CONTENT: &'static str = r#"/*
 * A promise cannot be cancelled in general. An operation that owns a resource
 * registers how to release it when its time runs out.
 */
const cancellations = new WeakMap<Promise<unknown>, () => void>();

function cancellableOperation<T>(
  operation: Promise<T>,
  cancel: () => void,
): Promise<T> {
  cancellations.set(operation, cancel);

  return operation;
}

/* The longest delay a JavaScript timer can hold. */
const MAX_TIMER_MILLISECONDS = 2_147_483_647;

async function withTimeout<T>(
  milliseconds: number,
  operation: Promise<T>,
): Promise<T> {
  return await new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      cancellations.get(operation)?.();
      reject(new Error("operation timed out"));
    }, Math.min(milliseconds, MAX_TIMER_MILLISECONDS));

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
