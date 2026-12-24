import { createRoot } from "react-dom/client";
import { App } from "./app/app";
import { Store, StoreContext } from "./app/store";
import { createBackend } from "./backend";
import "./styles/tokens.css";
import "./styles/app.css";

const store = new Store(createBackend());
void store.load();
createRoot(document.getElementById("root")!).render(<StoreContext value={store}><App /></StoreContext>);
