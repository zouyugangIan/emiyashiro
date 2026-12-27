// CPAL starts its output stream before the first user gesture. A blocked
// stream needs resume() on that same context, inside the input callback.
function resumeOnInput(context) {
    const listeners = new AbortController();
    const options = { capture: true, passive: true, signal: listeners.signal };
    const retry = () => {
        context.resume().catch(error => console.warn("Could not resume game audio", error));
    };
    for (const event of ["keydown", "pointerdown", "pointerup", "touchend"]) {
        window.addEventListener(event, retry, options);
    }
    context.addEventListener("statechange", () => {
        if (context.state === "running" || context.state === "closed") listeners.abort();
    }, options);
}

// Trunk's initializer streams decompressed bytes into WebAssembly compilation.
// Its reported total precedes wasm-opt, so show decoded MiB instead of a false percentage.
export default function boot() {
    const status = document.getElementById("status");
    // Bevy owns the context and wasm-bindgen already cached its constructor.
    // Observe the startup resume call only while Trunk initializes the game.
    const audio = window.AudioContext?.prototype;
    const resume = audio?.resume;
    let last = 0;
    return {
        onStart() {
            if (!resume) return;
            audio.resume = function () {
                if (this.state === "suspended" || this.state === "interrupted") resumeOnInput(this);
                return resume.call(this);
            };
        },
        onComplete() {
            if (resume) audio.resume = resume;
        },
        onProgress({ current, total }) {
            const mib = Math.floor(current / 1048576);
            if (current === total) {
                status.textContent = "Starting game…";
            } else if (mib > last) {
                status.textContent = `Loading game · ${mib} MiB`;
                last = mib;
            }
        },
        onFailure(error) {
            console.error(error);
            status.textContent = "Loading failed. Refresh to retry.";
        },
        onSuccess() {
            // The canvas covers this placeholder as soon as Bevy presents a frame.
            status.textContent = "Preparing menu…";
        },
    };
}
