// Free the Vite dev port (5173) before `npm run dev` / `npm start`.
// Best-effort only: never fails the parent script (always exits 0).
const { execSync } = require("child_process");
const net = require("net");

const PORT = 5173;

function portInUse(port) {
  return new Promise((resolve) => {
    const server = net.createServer();
    server.once("error", () => resolve(true));
    server.once("listening", () => server.close(() => resolve(false)));
    server.listen(port, "127.0.0.1");
  });
}

function killOnPort(port) {
  try {
    if (process.platform === "win32") {
      const out = execSync(`netstat -ano -p tcp`, { encoding: "utf8" });
      const pids = new Set();
      for (const line of out.split(/\r?\n/)) {
        const parts = line.trim().split(/\s+/);
        // TCP  127.0.0.1:5173  0.0.0.0:0  LISTENING  <pid>
        if (parts.length >= 5 && parts[1] && parts[1].endsWith(`:${port}`) && parts[3] === "LISTENING") {
          pids.add(parts[4]);
        }
      }
      for (const pid of pids) {
        if (pid && pid !== "0" && Number(pid) !== process.pid) {
          try { execSync(`taskkill /PID ${pid} /F`, { stdio: "ignore" }); } catch {}
          console.log(`[free-ports] killed PID ${pid} on port ${port}`);
        }
      }
    } else {
      execSync(`fuser -k ${port}/tcp 2>/dev/null || true`, { stdio: "ignore", shell: "/bin/sh" });
      console.log(`[free-ports] freed port ${port}`);
    }
  } catch {
    // Ignore: Vite will report a clear error if the port is still taken.
  }
}

(async () => {
  if (await portInUse(PORT)) {
    console.log(`[free-ports] port ${PORT} in use, freeing...`);
    killOnPort(PORT);
  }
  process.exit(0);
})();
