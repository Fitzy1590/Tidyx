import { Component, type ReactNode } from "react";

/** Without this a render error leaves a blank window. Shows the message so it can be reported. */
export class ErrorBoundary extends Component<{ children: ReactNode }, { error: Error | null }> {
  state = { error: null as Error | null };
  static getDerivedStateFromError(error: Error) {
    return { error };
  }
  render() {
    const { error } = this.state;
    if (!error) return this.props.children;
    return (
      <div role="alert" style={{ padding: 32, maxWidth: 720 }}>
        <h2 style={{ font: "600 20px var(--f-head)", marginBottom: 8 }}>Something went wrong</h2>
        <p className="muted" style={{ marginBottom: 16 }}>The screen failed to draw. Reload to continue. Your files were not touched.</p>
        <pre style={{ whiteSpace: "pre-wrap", fontSize: 12, marginBottom: 16 }}>{error.message}{"\n"}{error.stack?.split("\n").slice(0, 6).join("\n")}</pre>
        <button className="btn pri" onClick={() => location.reload()}>Reload</button>
      </div>
    );
  }
}
