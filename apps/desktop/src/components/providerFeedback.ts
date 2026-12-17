// Responses can include HTML, stack traces, private URLs and credentials.
// Only display authored guidance by default, with optional redacted diagnostics.

const SECRET_PATTERNS =
  /(AIza[0-9A-Za-z_-]{16,}|sk-[0-9A-Za-z_-]{12,}|Bearer\s+[0-9A-Za-z._-]{12,}|key=[0-9A-Za-z_-]{12,})/gi;

export function redactTechnicalError(error: unknown): string {
  return String(error ?? "")
    .replace(SECRET_PATTERNS, "[redacted]")
    .replace(/\s+/g, " ")
    .trim()
    .slice(0, 320);
}

export function providerProblem(error: unknown): string {
  const text = String(error ?? "");
  if (/429|rate.?limit|quota|resource_exhausted|billing|insufficient_quota/i.test(text)) {
    return "Usage limit reached or provider temporarily busy. Check your plan or try again shortly.";
  }
  if (/401|unauthorized|expired|invalid.*key|api key not valid/i.test(text)) {
    return "Check your API key or sign in again to reconnect.";
  }
  if (/403|forbidden|permission denied|api.*disabled|not enabled/i.test(text)) {
    return "Access denied. Check that your account and API access are enabled for this model.";
  }
  if (/region|country|location.*not supported/i.test(text)) {
    return "This model is not available in your region. Choose another model or provider.";
  }
  if (/vision|image.*not supported|multimodal/i.test(text)) {
    return "Choose a model that can understand screenshots.";
  }
  if (/MAX_TOKENS|output limit/i.test(text)) {
    return "The model ran out of output room while thinking. Try a Flash model.";
  }
  if (/SAFETY|RECITATION|PROHIBITED_CONTENT/i.test(text)) {
    return "The provider declined to process this screen. Try another phrasing or window.";
  }
  if (/timed? ?out|timeout/i.test(text)) {
    return "Connection timed out. Check your internet connection and try again.";
  }
  if (/codex.*(login|sign in)|sign in.*codex/i.test(text)) {
    return "Sign in through Codex, then test the connection again.";
  }
  if (/install|not found on path/i.test(text)) {
    return "Install the required desktop tool and restart OpenSkydive.";
  }
  if (/404|unknown model|model not found|deprecated/i.test(text)) {
    return "Choose another available model and check the provider address.";
  }
  if (/refused|offline|unreachable|network|dns/i.test(text)) {
    return "Check your internet connection or start your local model server.";
  }
  if (/cancelled|canceled/i.test(text)) {
    return "Sign-in cancelled. You can try again.";
  }
  if (/no free model/i.test(text)) {
    return "No free models are available. Choose another provider.";
  }
  return "Unavailable right now. Check the provider settings and try again.";
}
