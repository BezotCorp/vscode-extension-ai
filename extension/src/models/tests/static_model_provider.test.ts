import { describe, expect, it } from 'vitest';

import { StaticModelProvider } from '../static_model_provider';

describe('model providers', () => {
  it('lists only the configured model for a provider that has no list', async () => {
    expect(await new StaticModelProvider('customBackend', 'm').listModels()).toEqual([
      { id: 'm', name: 'm', provider: 'customBackend' },
    ]);
  });
});
