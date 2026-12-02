import workerScript from "./gen-parallel/worker_script.js";

/** `wasm-bindgen-rayon` の `wbg_rayon_PoolBuilder` と互換な最小インターフェース。 */
export interface PoolBuilder {
  numThreads(): number;
  receiver(): number;
  build(): void;
}

interface NodeWorker {
  on(event: "message", listener: (data: unknown) => void): void;
  off(event: "message" | "error", listener: (data: unknown) => void): void;
  once(event: "error", listener: (err: unknown) => void): void;
  postMessage(value: unknown): void;
  terminate(): Promise<number>;
  unref(): void;
}

interface NodeWorkerThreads {
  Worker: new (filename: string, options: { eval: boolean }) => NodeWorker;
}

interface NodeProcess {
  versions?: { node?: string };
  getBuiltinModule?: (id: string) => unknown;
}

const READY_MESSAGE = "wasm_bindgen_worker_ready";

// ワーカー参照を保持し、アイドル中に GC で回収されないようにする。
// Node / Bun では main/worker の双方で unref しているため、プロセス終了自体は妨げない。
const activeWorkers: unknown[] = [];

function buildNodeWorkerCode(): string {
  return `${workerScript}
const { parentPort } = require("node:worker_threads");
parentPort.once("message", async ({ init, receiver }) => {
  await __wbg_init(init);
  parentPort.postMessage(${JSON.stringify(READY_MESSAGE)});
  // wbg_rayon_start_worker が Atomics.wait で永続待機に入る前に参照を外す。
  parentPort.unref?.();
  wbg_rayon_start_worker(receiver);
});
`;
}

function buildWebWorkerCode(): string {
  return `${workerScript}
self.addEventListener(
  "message",
  async ({ data: { init, receiver } }) => {
    await __wbg_init(init);
    self.postMessage(${JSON.stringify(READY_MESSAGE)});
    wbg_rayon_start_worker(receiver);
  },
  { once: true },
);
`;
}

async function loadNodeWorkerThreads(): Promise<NodeWorkerThreads | undefined> {
  const proc = (globalThis as { process?: NodeProcess }).process;
  const builtin = proc?.getBuiltinModule?.("node:worker_threads") as
    | NodeWorkerThreads
    | undefined;
  if (builtin !== undefined) return builtin;
  if (proc?.versions?.node !== undefined) {
    // ブラウザ用バンドラーが node: 組み込みモジュールを静的解決しないよう計算文字列で読み込む。
    const specifier = ["node", "worker_threads"].join(":");
    return (await import(/* @vite-ignore */ specifier)) as NodeWorkerThreads;
  }
  return undefined;
}

async function spawnNodeWorkers(
  WorkerCtor: NodeWorkerThreads["Worker"],
  count: number,
  initPayload: unknown,
): Promise<NodeWorker[]> {
  const code = buildNodeWorkerCode();
  const spawned: NodeWorker[] = [];
  try {
    return await Promise.all(
      Array.from({ length: count }, () => {
        const worker = new WorkerCtor(code, { eval: true });
        spawned.push(worker);
        worker.unref();
        return new Promise<NodeWorker>((resolve, reject) => {
          const onMessage = (data: unknown) => {
            if (data !== READY_MESSAGE) return;
            worker.off("message", onMessage);
            worker.off("error", reject);
            resolve(worker);
          };
          worker.on("message", onMessage);
          worker.once("error", reject);
          worker.postMessage(initPayload);
        });
      }),
    );
  } catch (err) {
    for (const worker of spawned) void worker.terminate();
    throw err;
  }
}

async function spawnWebWorkers(
  count: number,
  initPayload: unknown,
): Promise<Worker[]> {
  const url = URL.createObjectURL(
    new Blob([buildWebWorkerCode()], { type: "text/javascript" }),
  );
  const spawned: Worker[] = [];
  try {
    return await Promise.all(
      Array.from({ length: count }, () => {
        const worker = new Worker(url, { type: "module" });
        spawned.push(worker);
        return new Promise<Worker>((resolve, reject) => {
          const onMessage = (event: MessageEvent<unknown>) => {
            if (event.data !== READY_MESSAGE) return;
            worker.removeEventListener("message", onMessage);
            worker.removeEventListener("error", onError);
            resolve(worker);
          };
          const onError = (event: ErrorEvent) => {
            worker.removeEventListener("message", onMessage);
            reject(
              event.error instanceof Error
                ? event.error
                : new Error(event.message || "worker initialization failed"),
            );
          };
          worker.addEventListener("message", onMessage);
          worker.addEventListener("error", onError, { once: true });
          worker.postMessage(initPayload);
        });
      }),
    );
  } catch (err) {
    for (const worker of spawned) worker.terminate();
    throw err;
  } finally {
    URL.revokeObjectURL(url);
  }
}

/**
 * `wasm-bindgen-rayon` がプール初期化時に呼び出すワーカー起動フック。
 */
export async function startWorkers(
  module: WebAssembly.Module,
  memory: WebAssembly.Memory,
  builder: PoolBuilder,
): Promise<void> {
  const count = builder.numThreads();
  if (count <= 0) {
    throw new RangeError("threads must be positive");
  }
  const initPayload = {
    init: { module_or_path: module, memory },
    receiver: builder.receiver(),
  };

  const nodeWorkers = await loadNodeWorkerThreads();
  if (nodeWorkers !== undefined) {
    activeWorkers.push(
      ...(await spawnNodeWorkers(nodeWorkers.Worker, count, initPayload)),
    );
  } else if (typeof Worker !== "undefined") {
    activeWorkers.push(...(await spawnWebWorkers(count, initPayload)));
  } else {
    throw new Error("worker threads are not available in this environment");
  }
  builder.build();
}
