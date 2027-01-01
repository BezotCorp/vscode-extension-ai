export type CodeCheckStatus = 'valid' | 'invalid' | 'indeterminate';

export type CodeDiagnostic = {
  path: string;
  line?: number;
  column?: number;
  severity: string;
  message: string;
  code?: string;
};

export type CodeCheckResult = {
  path: string;
  status: CodeCheckStatus;
  diagnostics: CodeDiagnostic[];
  message?: string;
  suggestedScope?: string;
};
