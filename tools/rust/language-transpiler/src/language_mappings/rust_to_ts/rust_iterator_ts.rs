pub(crate) struct RustIteratorTs;

impl RustIteratorTs {
    pub(crate) const RUNTIME: &'static str = r#"export function rustTake<T>(
  values: Iterable<T>,
  count: number | bigint,
): IterableIterator<T> {
  const limit = BigInt(usize.fromInteger(count));

  return (function* (): IterableIterator<T> {
    let remaining = limit;

    if (remaining === 0n) {
      return;
    }

    const iterator = values[Symbol.iterator]();

    while (remaining > 0n) {
      const item = iterator.next();

      if (item.done) {
        return;
      }

      remaining--;
      yield item.value;
    }
  })();
}

export function rustCount<T>(
  values: Iterable<T>,
): Usize {
  let count = 0n;
  const iterator = values[Symbol.iterator]();

  while (!iterator.next().done) {
    count++;
  }

  return usize.fromInteger(count);
}

export function rustAny<T>(
  values: Iterable<T>,
  predicate: (value: T) => boolean,
): boolean {
  const iterator = values[Symbol.iterator]();

  while (true) {
    const item = iterator.next();

    if (item.done) {
      return false;
    }

    if (predicate(item.value)) {
      return true;
    }
  }
}

export function rustAll<T>(
  values: Iterable<T>,
  predicate: (value: T) => boolean,
): boolean {
  const iterator = values[Symbol.iterator]();

  while (true) {
    const item = iterator.next();

    if (item.done) {
      return true;
    }

    if (!predicate(item.value)) {
      return false;
    }
  }
}

export function rustNext<T>(
  values: Iterator<T>,
): T | null {
  const item = values.next();

  return item.done ? null : item.value;
}

export function rustFind<T>(
  values: Iterable<T>,
  predicate: (value: T) => boolean,
): T | null {
  const iterator = values[Symbol.iterator]();

  while (true) {
    const item = iterator.next();

    if (item.done) {
      return null;
    }

    if (predicate(item.value)) {
      return item.value;
    }
  }
}

export function* rustFilter<T>(
  values: Iterable<T>,
  predicate: (value: T) => boolean,
): IterableIterator<T> {
  const iterator = values[Symbol.iterator]();

  while (true) {
    const item = iterator.next();

    if (item.done) {
      return;
    }

    if (predicate(item.value)) {
      yield item.value;
    }
  }
}

export function rustCollect<T>(
  values: Iterable<T>,
): T[] {
  return Array.from(values);
}

export function rustSkip<T>(
  values: Iterable<T>,
  count: number | bigint,
): IterableIterator<T> {
  const limit = BigInt(usize.fromInteger(count));

  return (function* (): IterableIterator<T> {
    let remaining = limit;
    const iterator = values[Symbol.iterator]();

    while (remaining > 0n) {
      if (iterator.next().done) {
        return;
      }

      remaining--;
    }

    while (true) {
      const item = iterator.next();

      if (item.done) {
        return;
      }

      yield item.value;
    }
  })();
}
"#;
}
