// Responses can include HTML, stack traces, private URLs and request data.
// Only display guidance authored here.
export function providerProblem(error: unknown) {
  const text = String(error);
  if (/429|rate.limit|quota/i.test(text)) return "Usage limit reached. Check your plan or try again later.";
  if (/401|unauthorized|expired|invalid.*key/i.test(text)) return "Authentication failed. Sign in again or check your API key.";
  if (/403|forbidden|permission denied/i.test(text)) return "Access denied. Check that your account can use this model.";
  if (/timed? ?out|timeout/i.test(text)) return "Connection timed out. Check your network and try again.";
  if (/codex.*(login|sign in)|sign in.*codex/i.test(text)) return "Sign in through Codex, then test the connection again.";
  if (/install|not found on path/i.test(text)) return "Check that the provider’s desktop tool is installed and restart OpenSkydive.";
  if (/404|unknown model|model not found/i.test(text)) return "Check the model name and server address.";
  if (/refused|offline|unreachable|network|dns/i.test(text)) return "Can’t reach the provider. Check the connection or start your local server.";
  if (/cancelled|canceled/i.test(text)) return "Sign-in cancelled. You can try again.";
  if (/no free model/i.test(text)) return "No free models are available. Choose another provider.";
  return "Unavailable right now. Check the provider settings and try again.";
}
