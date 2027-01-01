import type { CodeDiagnostic } from './check_code_types';

export type CodeTestStatus = 'passed' | 'failed';

export type FailedCodeTest = {
  name: string;
  output?: string;
};

export type CodeTestResult = {
  requestedPaths: string[];
  executionScope: string;
  status: CodeTestStatus;
  failedTests: FailedCodeTest[];
  diagnostics: CodeDiagnostic[];
  message: string;
};
