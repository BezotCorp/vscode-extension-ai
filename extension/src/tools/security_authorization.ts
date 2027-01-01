// A decision for one operation. Revalidation never starts a new operation or grants access.
export interface SecurityAuthorization {
  revalidate(): Promise<void>;
}
