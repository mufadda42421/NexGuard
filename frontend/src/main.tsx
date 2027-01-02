import React from 'react';
import ReactDOM from 'react-dom/client';
import './index.css';
import { AppProvider } from './state/store';
import { applyTheme, getStoredTheme } from './lib/theme';
import App from './App';

applyTheme(getStoredTheme());

class ErrorBoundary extends React.Component<
  { children: React.ReactNode },
  { error: Error | null }
> {
  state: { error: Error | null } = { error: null };

  static getDerivedStateFromError(error: Error) {
    return { error };
  }

  render() {
    if (this.state.error) {
      return (
        <div style={{ minHeight: '100vh', display: 'flex', alignItems: 'center', justifyContent: 'center', padding: 24 }}>
          <div style={{ maxWidth: 560 }}>
            <h1 style={{ fontSize: 20, fontWeight: 600, marginBottom: 8 }}>NexGuard hit an error</h1>
            <p style={{ fontSize: 14, opacity: 0.8, marginBottom: 12 }}>
              The interface could not render. Restart the app. If the problem stays, send this message:
            </p>
            <pre style={{ fontSize: 12, whiteSpace: 'pre-wrap', opacity: 0.9 }}>{String(this.state.error?.message ?? this.state.error)}</pre>
          </div>
        </div>
      );
    }
    return this.props.children;
  }
}

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <ErrorBoundary>
      <AppProvider>
        <App />
      </AppProvider>
    </ErrorBoundary>
  </React.StrictMode>,
);
