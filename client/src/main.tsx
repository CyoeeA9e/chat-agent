import { render } from "solid-js/web";

import App from "./App";
import { backend } from "./backend/client";
import { showWindow } from "./platform/window";
import "./styles.css";

render(() => <App />, document.getElementById("root") as HTMLElement);

setTimeout(() => {
  showWindow();
  void backend.lifecycle.frontendReady();
}, 0);
