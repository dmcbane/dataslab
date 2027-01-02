import { Component, type ReactNode, StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { Trouble } from "./bits";
import { t } from "./lang";
import { loadPreferences } from "./preferences";
import "./style.css";

/** Without it, a mistake in the app would leave an empty window. */
class Guard extends Component<{ children: ReactNode }, { error: unknown }> {
  state = { error: null as unknown };

  static getDerivedStateFromError(error: unknown) {
    return { error };
  }

  render() {
    if (this.state.error === null) return this.props.children;
    return (
      <Trouble error={this.state.error}>
        <button onClick={() => location.reload()}>{t("Start the window again")}</button>
      </Trouble>
    );
  }
}

const unread = loadPreferences();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Guard>
      <App unread={unread} />
    </Guard>
  </StrictMode>,
);
