import "./lib/design/fonts.css";
import "./lib/boot";
import "./lib/design/tokens.css";
import "./lib/design/base.css";
import "./lib/design/motion.css";
import { createClient } from "./lib/ipc/select";
import { initStores } from "./lib/stores";
import { mount } from "svelte";
import App from "./App.svelte";

const chosen = await createClient();
void initStores(chosen.client, chosen.seed);
mount(App, { target: document.body });
