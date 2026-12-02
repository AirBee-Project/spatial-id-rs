import { run } from "./scenario.mjs";

const parallel =
  new URLSearchParams(location.search).get("mode") === "parallel";
run(parallel).then(
  (out) => {
    window.__result = { ok: true, out };
  },
  (err) => {
    window.__result = { ok: false, out: String(err?.stack ?? err) };
  },
);
