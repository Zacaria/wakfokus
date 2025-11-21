<script lang="ts">
  import { onMount } from "svelte";
  import { open as openDialog } from "@tauri-apps/api/dialog";
  import { open as openExternal } from "@tauri-apps/api/shell";
  import { appWindow } from "@tauri-apps/api/window";
  import Button from "$lib/components/ui/button/Button.svelte";
  import Switch from "$lib/components/ui/switch/Switch.svelte";
  import Checkbox from "$lib/components/ui/checkbox/Checkbox.svelte";
  import Select from "$lib/components/ui/select/Select.svelte";
  import {
    Tabs,
    TabsList,
    TabsTrigger,
    TabsContent,
  } from "$lib/components/ui/tabs";
  import { Toaster } from "$lib/components/ui/toast";
  import { toast } from "$lib/components/ui/toast";
  import {
    config,
    runtime,
    logs,
    ready,
    lastEvent,
    auxVisible,
    initAppState,
  } from "$lib/stores/app";
  import type {
    CaptureRegion,
    NotificationPosition,
    PermissionState,
    RuntimeSnapshot,
    Theme,
    WindowSnapshot,
  } from "$lib/types";
  import {
    copySoundFile,
    focusWindow,
    openPermissionSettings,
    setNotificationPosition,
    setTheme,
    toggleFocus,
    toggleNotify,
    toggleNotifyEnd,
    toggleSound,
    setAuxVisible,
    openCalibrationWindow,
    savePassRegion,
  } from "$lib/api";

  const positionOptions: { value: NotificationPosition; label: string }[] = [
    { value: "top_left", label: "En haut à gauche" },
    { value: "top", label: "En haut" },
    { value: "top_right", label: "En haut à droite" },
    { value: "center", label: "Au centre" },
    { value: "bottom_left", label: "En bas à gauche" },
    { value: "bottom", label: "En bas" },
    { value: "bottom_right", label: "En bas à droite" },
  ];

  const themeOptions: { value: Theme; label: string }[] = [
    { value: "dark", label: "Thème sombre" },
    { value: "light", label: "Thème clair" },
  ];

  const permissionCopy: Record<PermissionState, string> = {
    granted: "",
    screen_recording_required:
      "Autorisez WakFocus dans Confidentialité > Enregistrement de l'écran pour activer la détection.",
    accessibility_required:
      "Donnez accès à Accessibilité pour cliquer automatiquement sur la fenêtre Wakfu.",
    unknown: "Autorisation requise pour continuer.",
  };

  let activeTab = "settings";

  onMount(() => {
    initAppState();
  });

  async function handleToggle(action: () => Promise<unknown>) {
    try {
      await action();
    } catch (err) {
      toast({ title: `Action impossible: ${String(err)}`, variant: "error" });
    }
  }

  async function handleSoundSelection() {
    const path = await openDialog({
      filters: [{ name: "Son (.wav)", extensions: ["wav"] }],
    });
    if (typeof path === "string") {
      await handleToggle(() => copySoundFile(path));
    }
  }

  async function handleFocusRequest(handleValue: number) {
    await handleToggle(() => focusWindow(handleValue));
  }

  async function handlePositionChange(value: string) {
    await handleToggle(() =>
      setNotificationPosition(value as NotificationPosition)
    );
  }

  async function handleThemeChange(value: string) {
    await handleToggle(() => setTheme(value as Theme));
  }

  async function handlePermissionLink(permission: PermissionState) {
    await handleToggle(() => openPermissionSettings(permission));
  }

  function onPositionSelect(event: CustomEvent<string>) {
    handlePositionChange(event.detail);
  }

  function onThemeSelect(event: CustomEvent<string>) {
    handleThemeChange(event.detail);
  }

  function detectionSummary(window: WindowSnapshot) {
    const d = window.detection;
    return `Combat: ${label(d.in_fight)} | Boutique: ${label(d.boutique_match)} | PA/PM: ${label(
      d.pa_pm_match
    )} | Pass: ${label(d.timeline_pass)} | Alliés: ${label(d.timeline_allies)} | Adversaires: ${label(
      d.timeline_opponents
    )}`;
  }

  function label(value: boolean) {
    return value ? "Oui" : "Non";
  }

  async function handleAuxVisibility(next: boolean) {
    auxVisible.set(next);
    await handleToggle(() => setAuxVisible(next));
  }

  function formatTimestamp(value: string) {
    try {
      return new Intl.DateTimeFormat("fr-FR", {
        hour: "2-digit",
        minute: "2-digit",
        second: "2-digit",
      }).format(new Date(value));
    } catch (_) {
      return value;
    }
  }

  function passRegionText(region?: CaptureRegion | null) {
    if (!region) return "Région par défaut";
    return `x:${region.x}, y:${region.y}, w:${region.width}, h:${region.height}`;
  }

  async function openCalibrator() {
    console.log("openCalibrator");
    try {
      await openCalibrationWindow();
      toast({ title: "Calibrateur ouvert" });
    } catch (err) {
      toast({
        title: `Impossible d'ouvrir le calibrateur: ${String(err)}`,
        variant: "error",
      });
    }
  }

  async function copyPassRegion() {
    const value = $config?.detection?.pass_region;
    if (!value) {
      toast({
        title: "Aucune région personnalisée enregistrée",
        variant: "warning",
      });
      return;
    }
    const text = `${value.x},${value.y},${value.width},${value.height}`;
    try {
      await navigator.clipboard.writeText(text);
      toast({ title: "Région copiée", description: text });
    } catch (err) {
      toast({
        title: `Impossible de copier: ${String(err)}`,
        variant: "error",
      });
    }
  }

  async function resetPassRegion() {
    await handleToggle(async () => {
      await savePassRegion(null);
      toast({ title: "Région PASS réinitialisée" });
    });
  }
</script>

<div class="h-screen w-full bg-transparent text-foreground">
  <div
    class="flex h-full flex-col rounded-3xl border border-border/40 bg-[rgba(6,9,15,0.85)] p-4 shadow-[0_20px_80px_rgba(0,0,0,0.55)]"
  >
    <header
      class="mb-4 flex items-center justify-between"
      data-tauri-drag-region
    >
      <div>
        <p class="text-xl font-semibold">WakFocus</p>
        <p class="text-xs text-muted-foreground">
          Surveillez vos combats sur Windows et macOS
        </p>
      </div>
      <div class="flex gap-2" data-tauri-drag-region={false}>
        <Button variant="ghost" size="sm" on:click={() => appWindow.minimize()}
          >_</Button
        >
        <Button variant="ghost" size="sm" on:click={() => appWindow.close()}
          >×</Button
        >
      </div>
    </header>

    {#if !$ready}
      <div
        class="flex flex-1 items-center justify-center text-sm text-muted-foreground"
      >
        Chargement du runtime…
      </div>
    {:else}
      <Tabs
        value={activeTab}
        on:change={(event) => (activeTab = event.detail)}
        className="flex-1"
      >
        <TabsList>
          <TabsTrigger value="settings">Paramètres</TabsTrigger>
          <TabsTrigger value="logs">Logs</TabsTrigger>
        </TabsList>

        <TabsContent
          value="settings"
          className="mt-4 space-y-4 border-none p-0"
        >
          {#if $runtime && $runtime.permission !== "granted"}
            <div
              class="flex items-start justify-between rounded-xl border border-amber-400/60 bg-amber-500/10 p-3 text-sm text-amber-100"
            >
              <p class="pr-4">{permissionCopy[$runtime.permission]}</p>
              <Button
                variant="secondary"
                size="sm"
                on:click={() => handlePermissionLink($runtime.permission)}
              >
                Ouvrir Préférences
              </Button>
            </div>
          {/if}

          <section
            class="space-y-3 rounded-2xl border border-border/40 bg-black/10 p-4"
          >
            <h2 class="text-base font-semibold">Notifications & focus</h2>
            <div class="grid gap-4 md:grid-cols-2">
              <div
                class="flex items-center justify-between rounded-lg border border-border/30 px-3 py-2"
              >
                <div>
                  <p class="text-sm font-medium">Focus automatique</p>
                  <p class="text-xs text-muted-foreground">
                    Active la fenêtre Wakfu dès que c'est votre tour.
                  </p>
                </div>
                <Switch
                  checked={$config?.focus_application ?? false}
                  on:change={() => handleToggle(toggleFocus)}
                />
              </div>
              <div
                class="flex items-center justify-between rounded-lg border border-border/30 px-3 py-2"
              >
                <div>
                  <p class="text-sm font-medium">Son de notification</p>
                  <p class="text-xs text-muted-foreground">
                    Joue le fichier Oplata ou votre son personnalisé.
                  </p>
                </div>
                <Switch
                  checked={$config?.enable_song ?? false}
                  on:change={() => handleToggle(toggleSound)}
                />
              </div>
              <div
                class="flex items-center justify-between rounded-lg border border-border/30 px-3 py-2"
              >
                <div>
                  <p class="text-sm font-medium">Notifier début de tour</p>
                  <p class="text-xs text-muted-foreground">
                    Affiche un pop-up quand un personnage doit jouer.
                  </p>
                </div>
                <Checkbox
                  checked={$config?.notify_user ?? false}
                  on:change={() => handleToggle(toggleNotify)}
                />
              </div>
              <div
                class="flex items-center justify-between rounded-lg border border-border/30 px-3 py-2"
              >
                <div>
                  <p class="text-sm font-medium">Notifier fin de tour</p>
                  <p class="text-xs text-muted-foreground">
                    Affiche un pop-up à la fin du tour.
                  </p>
                </div>
                <Checkbox
                  checked={$config?.notify_user_end_turn ?? false}
                  on:change={() => handleToggle(toggleNotifyEnd)}
                />
              </div>
              <div
                class="flex items-center justify-between rounded-lg border border-border/30 px-3 py-2"
              >
                <div>
                  <p class="text-sm font-medium">Fenêtre auxiliaire</p>
                  <p class="text-xs text-muted-foreground">
                    Affiche le nom du joueur actif dans une fenêtre flottante.
                  </p>
                </div>
                <Checkbox
                  checked={$auxVisible}
                  on:change={(event) => handleAuxVisibility(event.detail)}
                />
              </div>
            </div>
          </section>

          <section
            class="space-y-4 rounded-2xl border border-border/40 bg-black/10 p-4"
          >
            <h2 class="text-base font-semibold">Apparence</h2>
            <div class="grid gap-4 md:grid-cols-2">
              <div>
                <p class="mb-2 text-sm font-medium">Position du pop-up</p>
                <Select
                  value={$config?.notification_position ?? "bottom_right"}
                  options={positionOptions}
                  placeholder="Choisir"
                  on:change={onPositionSelect}
                />
              </div>
              <div>
                <p class="mb-2 text-sm font-medium">Thème</p>
                <Select
                  value={$config?.theme ?? "dark"}
                  options={themeOptions}
                  placeholder="Choisir"
                  on:change={onThemeSelect}
                />
              </div>
              <div class="space-y-2">
                <p class="text-sm font-medium">Son personnalisé</p>
                <div class="flex gap-3">
                  <Button variant="secondary" on:click={handleSoundSelection}
                    >Changer</Button
                  >
                  <Button
                    variant="ghost"
                    on:click={() =>
                      openExternal("https://naquos.github.io/Gearfu")}
                  >
                    Gearfu - Trieur d'items
                  </Button>
                </div>
              </div>
            </div>
          </section>

          <section
            class="space-y-3 rounded-2xl border border-border/40 bg-black/10 p-4"
          >
            <div class="flex items-center justify-between gap-3">
              <div>
                <h2 class="text-base font-semibold">Calibration PASS</h2>
                <p class="text-xs text-muted-foreground">
                  Ajustez la zone du bouton PASS sans relancer l'app.
                </p>
              </div>
              <Button size="sm" on:click={openCalibrator}>Calibrer</Button>
            </div>
            <div
              class="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-border/40 bg-black/20 px-3 py-3"
            >
              <div>
                <p class="text-sm font-medium">Région actuelle</p>
                <p class="text-xs text-muted-foreground">
                  {passRegionText($config?.detection?.pass_region ?? null)}
                </p>
              </div>
              <div class="flex gap-2">
                <Button size="sm" variant="secondary" on:click={copyPassRegion}
                  >Copier</Button
                >
                <Button
                  size="sm"
                  variant="ghost"
                  on:click={resetPassRegion}
                  disabled={!$config?.detection?.pass_region}
                >
                  Réinitialiser
                </Button>
              </div>
            </div>
          </section>

          <section
            class="space-y-3 rounded-2xl border border-border/40 bg-black/10 p-4"
          >
            <div class="flex items-center justify-between">
              <h2 class="text-base font-semibold">Fenêtres détectées</h2>
              <span class="text-sm text-muted-foreground"
                >{$runtime?.windows.length ?? 0} instances</span
              >
            </div>
            {#if $runtime && $runtime.windows.length > 0}
              <div class="space-y-3">
                {#each $runtime.windows as window (window.handle)}
                  <div
                    class="rounded-xl border border-border/30 bg-black/20 p-3"
                  >
                    <div
                      class="flex flex-wrap items-center justify-between gap-2"
                    >
                      <div>
                        <p class="text-sm font-semibold">
                          {window.character_name}
                        </p>
                        <p class="text-xs text-muted-foreground">
                          {window.title}
                        </p>
                      </div>
                      <div class="flex items-center gap-2">
                        <span
                          class={window.is_player_turn
                            ? "text-emerald-400 text-xs"
                            : "text-xs text-muted-foreground"}
                        >
                          {window.is_player_turn ? "Votre tour" : "En attente"}
                        </span>
                        <Button
                          size="sm"
                          variant="outline"
                          on:click={() => handleFocusRequest(window.handle)}
                        >
                          Focus
                        </Button>
                      </div>
                    </div>
                    <p class="mt-2 text-xs text-muted-foreground">
                      Dernière mise à jour: {formatTimestamp(
                        window.last_update
                      )}
                    </p>
                    <p
                      class="mt-1 text-xs leading-relaxed text-muted-foreground"
                    >
                      {detectionSummary(window)}
                    </p>
                  </div>
                {/each}
              </div>
            {:else}
              <p class="text-sm text-muted-foreground">
                Aucune fenêtre Wakfu détectée. Lancez le jeu et activez
                l'overlay de combat.
              </p>
            {/if}
          </section>

          {#if $lastEvent}
            <div
              class="rounded-xl border border-border/40 bg-black/20 p-3 text-xs text-muted-foreground"
            >
              Dernier événement: {$lastEvent.kind} — {#if $lastEvent.character_name}{$lastEvent.character_name}{/if}
            </div>
          {/if}
        </TabsContent>

        <TabsContent
          value="logs"
          className="mt-4 flex flex-1 flex-col overflow-hidden rounded-2xl border border-border/40 bg-black/10"
        >
          <div class="flex-1 overflow-auto p-4">
            {#if $logs.length === 0}
              <p class="text-sm text-muted-foreground">
                Aucun log pour le moment.
              </p>
            {:else}
              <ul class="space-y-2 text-xs">
                {#each $logs as entry, idx}
                  <li
                    class="rounded-md border border-border/30 bg-black/20 px-3 py-2 font-mono"
                  >
                    {entry}
                  </li>
                {/each}
              </ul>
            {/if}
          </div>
        </TabsContent>
      </Tabs>
    {/if}
  </div>

  <Toaster />
</div>
