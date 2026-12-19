import { describe, expect, it } from "vitest";

import { describeCspViolation, installCspReporter } from "./cspReport";

/** A violation as the browser reports it, built in the one place it can be: a test. */
function violation(fields: Partial<Record<string, unknown>>): Event {
  return Object.assign(new Event("securitypolicyviolation"), {
    violatedDirective: "img-src",
    blockedURI: "https://example.invalid/tracker.png",
    sourceFile: "",
    lineNumber: 0,
    ...fields,
  });
}

describe("the content security policy reporter", () => {
  /**
   * Given a resource the policy refused (a controlled, never-shipped probe: a remote image),
   * When the browser reports it,
   * Then the log line names the directive, the blocked address and the origin of the request.
   */
  it("logs a refused resource with its directive and address", () => {
    const lines: string[] = [];
    const page = new EventTarget();
    installCspReporter(page, (line) => lines.push(line));
    page.dispatchEvent(violation({}));
    expect(lines).toEqual(["[csp] blocked img-src https://example.invalid/tracker.png at page:0"]);
  });

  /** Given an inline refusal (no address), Then it is said to be inline, not blank. */
  it("names an inline refusal", () => {
    expect(
      describeCspViolation({
        violatedDirective: "script-src",
        blockedURI: "",
        sourceFile: "tauri://localhost/assets/index.js",
        lineNumber: 12,
      }),
    ).toBe("[csp] blocked script-src (inline) at tauri://localhost/assets/index.js:12");
  });

  /** Given no refusal, Then nothing is logged: the reporter is silent on a healthy page. */
  it("is silent until something is refused", () => {
    const lines: string[] = [];
    installCspReporter(new EventTarget(), (line) => lines.push(line));
    expect(lines).toEqual([]);
  });
});
