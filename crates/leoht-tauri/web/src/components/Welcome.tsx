// The first screen: one obvious thing to do (FR-FND-15). The words come from the model.

import { api } from "../api";

export function Welcome({ strings }: { strings: Record<string, string> }) {
  return (
    <div className="welcome">
      <div className="welcome-icon" aria-hidden="true" />
      <h2>{strings.welcomeTitle}</h2>
      <p>{strings.welcomeHint}</p>
      <button type="button" className="primary" onClick={() => void api.chooseFolder()} autoFocus>
        {strings.openFolder}
      </button>
      <p className="hint">⌘O also works.</p>
    </div>
  );
}
