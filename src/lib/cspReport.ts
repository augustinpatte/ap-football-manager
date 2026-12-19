/** The fields of a `securitypolicyviolation` event the log line is made of. */
export interface CspViolation {
  violatedDirective: string;
  blockedURI: string;
  sourceFile: string;
  lineNumber: number;
}

/** One log line for a refused resource: which directive refused what, and from where. */
export function describeCspViolation(event: CspViolation): string {
  return `[csp] blocked ${event.violatedDirective} ${event.blockedURI || "(inline)"} at ${event.sourceFile || "page"}:${event.lineNumber}`;
}

/**
 * Writes every refusal of the content security policy to the log. The policy blocks silently as far
 * as the page is concerned: a font, an image or a style it refuses just does not appear, so a policy
 * that is too tight would otherwise show up as an unexplained blank in a bug report.
 */
export function installCspReporter(target: EventTarget, log: (line: string) => void): void {
  target.addEventListener("securitypolicyviolation", (event) => {
    log(describeCspViolation(event as unknown as CspViolation));
  });
}
