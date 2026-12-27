import { Component, type ErrorInfo, type ReactNode } from "react";

interface Props {
  children: ReactNode;
}

interface State {
  hasError: boolean;
}

export class ErrorBoundary extends Component<Props, State> {
  state: State = { hasError: false };

  static getDerivedStateFromError(): State {
    return { hasError: true };
  }

  componentDidCatch(_error: Error, _info: ErrorInfo): void {
    // Intentionally omit logging sensitive user state.
  }

  render(): ReactNode {
    if (this.state.hasError) {
      return (
        <main className="shell">
          <section className="card" role="alert">
            <h1>Sovereign Meet</h1>
            <p className="error">
              An unexpected interface error occurred. Reload to reconnect.
            </p>
            <button onClick={() => window.location.reload()}>Reload</button>
          </section>
        </main>
      );
    }
    return this.props.children;
  }
}
