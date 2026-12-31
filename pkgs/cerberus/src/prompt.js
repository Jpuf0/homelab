// cerberus adds this to the chat page. When the guard isn't sure about a tool call, this
// asks you with a box, instead of the model asking you in the chat.
//
// It works by watching the page's own requests. The guard replies to a tool call with a
// question, we show it, then send the same call again along with your answer.
(() => {
  const realFetch = window.fetch;
  let queue = Promise.resolve(); // one question at a time

  window.fetch = async (url, options = {}) => {
    const path = new URL(url?.url ?? url, location.href).pathname;
    if (path !== "/tools" || options.method !== "POST") return realFetch(url, options);

    const send = (name, value) => {
      const headers = new Headers(options.headers);
      headers.set(name, value);
      return realFetch(url, { ...options, headers });
    };
    const reply = await send("X-Cerberus-Can-Ask", "yes");
    const id = reply.headers.get("X-Cerberus-Question");
    if (!id) return reply;

    const question = await reply.json();
    const answered = queue.then(() => ask(question, options.signal));
    queue = answered.catch(() => {});
    return send("X-Cerberus-Answer", `${(await answered) ? "allow" : "deny"} ${id}`);
  };

  // Resolves to true for allow, or false for deny.
  function ask({ tool, reason, details }, signal) {
    return new Promise((resolve, reject) => {
      const box = document.createElement("dialog");
      box.id = "cerberus";
      box.innerHTML = `
        <style>
          #cerberus {
            margin: auto; width: min(42rem, calc(100vw - 2rem)); padding: 1.25rem;
            border: 1px solid color-mix(in srgb, currentColor 20%, transparent);
            border-radius: 0.75rem;
            box-shadow: 0 10px 40px rgb(0 0 0 / 0.3); font-size: 0.95rem; line-height: 1.5;
          }
          #cerberus::backdrop { background: rgb(0 0 0 / 0.45); }
          #cerberus h2 { font-weight: 600; font-size: 1.05rem; }
          #cerberus p { margin: 0.5rem 0 0.75rem; }
          #cerberus pre {
            max-height: 40vh; overflow: auto; padding: 0.75rem; border-radius: 0.5rem;
            background: color-mix(in srgb, currentColor 7%, transparent);
            font-size: 0.8rem; white-space: pre-wrap; overflow-wrap: anywhere;
          }
          #cerberus div { display: flex; gap: 0.5rem; margin-top: 1rem; }
          #cerberus button {
            padding: 0.45rem 1rem; border-radius: 0.5rem; font-weight: 500; cursor: pointer;
            border: 1px solid color-mix(in srgb, currentColor 20%, transparent);
          }
          #cerberus .deny { background: #dc2626; border-color: #dc2626; color: white; }
        </style>
        <h2></h2><p></p><pre></pre>
        <div><button class="allow">Allow</button><button class="deny">Deny</button></div>`;
      // Match the page, whether it's light or dark
      const page = getComputedStyle(document.body);
      box.style.background = page.backgroundColor;
      box.style.color = page.color;
      // textContent, so nothing a model wrote can turn into part of the page
      box.querySelector("h2").textContent = `The guard isn't sure about this (${tool})`;
      box.querySelector("p").textContent = reason;
      box.querySelector("pre").textContent = details;

      const finish = (done) => {
        signal?.removeEventListener("abort", stop);
        box.remove();
        done();
      };
      const stop = () => finish(() => reject(new DOMException("Stopped", "AbortError")));
      if (signal?.aborted) return stop();
      signal?.addEventListener("abort", stop);
      box.querySelector(".allow").onclick = () => finish(() => resolve(true));
      box.querySelector(".deny").onclick = () => finish(() => resolve(false));
      box.oncancel = () => finish(() => resolve(false)); // the Escape key
      document.body.append(box);
      box.showModal();
      box.querySelector(".deny").focus(); // so pressing Enter by accident is safe
    });
  }
})();
