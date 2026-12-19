// Trunk's initializer streams decompressed bytes into WebAssembly compilation.
// Its reported total precedes wasm-opt, so show decoded MiB instead of a false percentage.
export default function boot() {
    const status = document.getElementById("status");
    let last = 0;
    return {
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
