import { describe, expect, it } from 'vitest';

import { estimatedCharacterBudget, estimatedCharactersForTokens } from '../token_estimation';

describe('token estimation', () => {
  it('estimates three characters per token', () => {
    expect(estimatedCharactersForTokens(1_000)).toBe(3_000);
    expect(estimatedCharactersForTokens(0)).toBe(0);
  });

  it('takes a share of that, rounded down', () => {
    expect(estimatedCharacterBudget(1_000, 0.4)).toBe(1_200);
    expect(estimatedCharacterBudget(1_001, 0.25)).toBe(750);
  });
});
