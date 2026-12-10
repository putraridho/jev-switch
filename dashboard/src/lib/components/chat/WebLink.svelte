<!-- A web link in the chat (a reply's link or a bare address, a prompt's address), in the calm
     style: italic and underlined. A click, Enter or a middle click opens it in the person's
     browser through the shell; the app's own webview never follows it. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { chat } from "../../stores/chat.svelte";
  import { toasts } from "../../ui/toasts.svelte";

  const { href, children }: { href: string; children: Snippet } = $props();

  function open(event: MouseEvent): void {
    event.preventDefault();
    void chat.openLink(href).then((opened) => {
      if (!opened)
        toasts.show({
          message: "The link could not be opened.",
          tone: "error",
        });
    });
  }
</script>

<a
  class="web-link"
  {href}
  title={href}
  rel="noreferrer"
  onclick={open}
  onauxclick={(event) => {
    if (event.button === 1) open(event);
  }}
>
  {@render children()}
</a>

<style>
  .web-link {
    color: inherit;
    font-style: italic;
    text-decoration: underline;
    text-underline-offset: 2px;
    cursor: pointer;
  }
  .web-link:hover {
    text-decoration-thickness: 2px;
  }
  .web-link:focus-visible {
    outline: var(--focus-ring) solid var(--color-accent);
    outline-offset: 1px;
    border-radius: var(--radius-small);
  }
</style>
