<script lang="ts">
  import { onMount, tick } from "svelte";
  import { open as openDialog } from "@tauri-apps/api/dialog";
  import { open as openExternal } from "@tauri-apps/api/shell";
  import { appWindow } from "@tauri-apps/api/window";
  import Button from "$lib/components/ui/button/Button.svelte";
  import UiIcon from "$lib/components/UiIcon.svelte";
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
    kikimeter,
    initAppState,
  } from "$lib/stores/app";
  import type {
    CaptureRegion,
    KikimeterStatePayload,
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
    setMatchThreshold,
    setPassDetectionEnabled,
    setTemplateSize,
    setScanInterval,
    setOcrSampleInterval,
    setOcrConfirmations,
    setOcrEnabled,
    setShowPassPreview,
    setShowPassSimilarity,
    setShowCheckFlash,
    setShowFightFlag,
    setShowPassFlag,
    setShowNameOcr,
    setShowOcrDebug,
    getKikimeterState,
    setKikimeterVisible,
    setKikimeterAlwaysOnTop,
    setKikimeterCharacterClass,
    setKikimeterClickThrough,
    setKikimeterLogPath,
    setKikimeterMetric,
    setKikimeterOpacity,
    setKikimeterPaused,
    setKikimeterScale,
    resetKikimeter,
    resetKikimeterCharacter,
    deleteKikimeterCharacter,
    saveProfile,
    loadProfile,
    deleteProfile,
  } from "$lib/api";
  import {
    classAsset,
    KIKIMETER_CLASSES,
    KIKIMETER_HISTORY_METRICS,
    KIKIMETER_METRICS,
  } from "$lib/kikimeter";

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
      "Autorisez WakFocus dans Confidentialité > Accessibilité pour cliquer automatiquement sur la fenêtre Wakfu.",
    unknown:
      "Autorisez WakFocus dans Confidentialité > Enregistrement de l'écran et Accessibilité pour activer la détection.",
  };

  let activeTab = "settings";
  let profileName = "";
  let lastActiveProfile = "";
  let matchThreshold = 0.1;
  $: matchThresholdDisplay = Number(matchThreshold).toFixed(2);
  let templateSize = 32;
  let passDetectionEnabled = true;
  let ocrEnabled = false;
  let scanInterval = 200;
  let ocrSampleInterval = 100;
  let ocrConfirmations = 5;
  let showPassPreview = true;
  let showPassSimilarity = true;
  let showCheckFlash = true;
  let showFightFlag = true;
  let showPassFlag = true;
  let showNameOcr = true;
  let showOcrDebug = false;
  let kikimeterOpacity = 42;
  let kikimeterScale = 100;
  let classPickerCharacter: string | null = null;
  let classPickerDialog: HTMLButtonElement | null = null;
  let classPickerTrigger: HTMLButtonElement | null = null;
  const numberFormatter = new Intl.NumberFormat("fr-FR");

  $: selectedClassBreed =
    $kikimeter?.history.characters.find(
      (character) => character.name === classPickerCharacter,
    )?.class_override ?? null;

  onMount(() => {
    initAppState();
  });

  $: if (
    $config?.active_profile &&
    $config.active_profile !== lastActiveProfile
  ) {
    profileName = $config.active_profile;
    lastActiveProfile = $config.active_profile;
  }

  $: if ($config?.detection?.match_threshold !== undefined) {
    matchThreshold = $config.detection.match_threshold;
  }

  $: if ($config?.detection?.pass_detection_enabled !== undefined) {
    passDetectionEnabled = $config.detection.pass_detection_enabled ?? true;
  }

  $: if ($config?.detection?.pass_template_size !== undefined) {
    templateSize = $config.detection.pass_template_size;
  }

  $: if ($config?.detection?.ocr_enabled !== undefined) {
    ocrEnabled = $config.detection.ocr_enabled ?? false;
  }

  $: if ($config?.detection?.scan_interval_ms !== undefined) {
    scanInterval = $config.detection.scan_interval_ms ?? 200;
  }

  $: if ($config?.detection?.ocr_sample_interval_ms !== undefined) {
    ocrSampleInterval = $config.detection.ocr_sample_interval_ms ?? 100;
  }

  $: if ($config?.detection?.ocr_confirmations !== undefined) {
    ocrConfirmations = $config.detection.ocr_confirmations ?? 5;
  }

  $: if ($config?.overlay) {
    showPassPreview = $config.overlay.show_pass_preview ?? true;
    showPassSimilarity = $config.overlay.show_pass_similarity ?? true;
    showCheckFlash = $config.overlay.show_check_flash ?? true;
    showFightFlag = $config.overlay.show_fight_flag ?? true;
    showPassFlag = $config.overlay.show_pass_flag ?? true;
    showNameOcr = $config.overlay.show_name_ocr ?? true;
    showOcrDebug = $config.overlay.show_ocr_debug ?? false;
  }

  $: if ($kikimeter?.config) {
    kikimeterOpacity = $kikimeter.config.opacity;
    kikimeterScale = $kikimeter.config.scale;
  }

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

  function checkboxValue(event: Event) {
    return (event.currentTarget as HTMLInputElement).checked;
  }

  function inputValue(event: Event) {
    return (event.currentTarget as HTMLInputElement).value;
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

  const nameRegionText = passRegionText;

  async function openCalibrator() {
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

  async function handleMatchThresholdChange(value: number | string) {
    const num = Math.round(Number(value) * 100) / 100;
    if (Number.isNaN(num)) return;
    matchThreshold = num;
    await handleToggle(() => setMatchThreshold(num));
  }

  async function handlePassDetectionToggle(next: boolean) {
    passDetectionEnabled = next;
    await handleToggle(() => setPassDetectionEnabled(next));
  }

  async function handleTemplateSizeChange(value: number | string) {
    const num = typeof value === "string" ? Number(value) : value;
    templateSize = num;
    await handleToggle(() => setTemplateSize(num));
  }

  async function handleScanIntervalChange(value: number | string) {
    const num = typeof value === "string" ? Number(value) : value;
    if (Number.isNaN(num)) return;
    scanInterval = num;
    await handleToggle(() => setScanInterval(num));
  }

  async function handleOcrSampleIntervalChange(value: number | string) {
    const num = typeof value === "string" ? Number(value) : value;
    if (Number.isNaN(num)) return;
    ocrSampleInterval = num;
    await handleToggle(() => setOcrSampleInterval(num));
  }

  async function handleOcrConfirmationsChange(value: number | string) {
    const num = typeof value === "string" ? Number(value) : value;
    if (Number.isNaN(num)) return;
    ocrConfirmations = num;
    await handleToggle(() => setOcrConfirmations(num));
  }

  async function handleOcrToggle(next: boolean) {
    ocrEnabled = next;
    await handleToggle(() => setOcrEnabled(next));
  }

  async function handleAuxToggle(
    kind:
      | "preview"
      | "similarity"
      | "flash"
      | "fight"
      | "pass"
      | "name"
      | "ocr_debug",
    next: boolean
  ) {
    switch (kind) {
      case 'preview':
        showPassPreview = next;
        await handleToggle(() => setShowPassPreview(next));
        break;
      case 'similarity':
        showPassSimilarity = next;
        await handleToggle(() => setShowPassSimilarity(next));
        break;
      case 'flash':
        showCheckFlash = next;
        await handleToggle(() => setShowCheckFlash(next));
        break;
      case 'fight':
        showFightFlag = next;
        await handleToggle(() => setShowFightFlag(next));
        break;
      case 'pass':
        showPassFlag = next;
        await handleToggle(() => setShowPassFlag(next));
        break;
      case 'name':
        showNameOcr = next;
        await handleToggle(() => setShowNameOcr(next));
        break;
      case 'ocr_debug':
        showOcrDebug = next;
        await handleToggle(() => setShowOcrDebug(next));
        break;
    }
  }

  async function handleSaveProfile(name?: string) {
    const target = (name ?? profileName).trim();
    if (!target) {
      toast({ title: "Nom de profil requis", variant: "error" });
      return;
    }
    await handleToggle(() => saveProfile(target));
    profileName = target;
  }

  async function handleLoadProfile(name: string) {
    const target = name.trim();
    if (!target) return;
    await handleToggle(() => loadProfile(target));
    profileName = target;
  }

  async function handleDeleteProfile(name: string) {
    const target = name.trim();
    if (!target) return;
    if (!confirm(`Supprimer le profil "${target}" ?`)) return;
    await handleToggle(() => deleteProfile(target));
    if (profileName === target) {
      profileName = $config?.active_profile ?? "";
    }
  }

  async function handleKikimeterAction(
    action: () => Promise<KikimeterStatePayload>,
  ) {
    try {
      kikimeter.set(await action());
    } catch (error) {
      try {
        kikimeter.set(await getKikimeterState());
      } catch {
        // Keep the last authoritative snapshot when the backend is unavailable.
      }
      toast({ title: `Action Kikimeter impossible: ${String(error)}`, variant: "error" });
    }
  }

  async function chooseKikimeterLog() {
    const path = await openDialog({
      filters: [{ name: "Journal Wakfu", extensions: ["log"] }],
    });
    if (typeof path === "string") {
      await handleKikimeterAction(() => setKikimeterLogPath(path));
    }
  }

  async function openClassPicker(name: string, event: MouseEvent) {
    classPickerCharacter = name;
    classPickerTrigger = event.currentTarget as HTMLButtonElement;
    await tick();
    classPickerDialog?.focus();
  }

  function closeClassPicker() {
    classPickerCharacter = null;
    classPickerTrigger?.focus();
    classPickerTrigger = null;
  }

  function handleClassPickerKeydown(event: KeyboardEvent) {
    if (classPickerCharacter && event.key === "Escape") {
      event.preventDefault();
      closeClassPicker();
    }
  }

  function handleClassPickerBackdrop(event: MouseEvent) {
    if (event.target === event.currentTarget) closeClassPicker();
  }

  function chooseKikimeterClass(breed: number | null) {
    const name = classPickerCharacter;
    if (!name) return;
    closeClassPicker();
    void handleKikimeterAction(() => setKikimeterCharacterClass(name, breed));
  }

  async function handleResetKikimeterCharacter(name: string) {
    if (!confirm(`Réinitialiser les statistiques de "${name}" ?`)) return;
    await handleKikimeterAction(() => resetKikimeterCharacter(name));
  }

  async function handleDeleteKikimeterCharacter(name: string) {
    if (!confirm(`Supprimer "${name}" et tout son historique ?`)) return;
    await handleKikimeterAction(() => deleteKikimeterCharacter(name));
  }

  function kikimeterPortrait(character: {
    class_override?: number | null;
    detected_breed?: number | null;
  }) {
    return classAsset(character.class_override ?? character.detected_breed);
  }
</script>

<svelte:window on:keydown={handleClassPickerKeydown} />

<div class="h-screen w-full overflow-hidden bg-transparent text-foreground">
  <div
    class="flex h-full min-h-0 flex-col rounded-3xl border border-border/40 bg-[rgba(6,9,15,0.85)] p-4 shadow-[0_20px_80px_rgba(0,0,0,0.55)]"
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
        className="min-h-0 flex-1 overflow-hidden"
      >
        <TabsList>
          <TabsTrigger value="settings">Paramètres</TabsTrigger>
          <TabsTrigger value="kikimeter">Kikimeter</TabsTrigger>
          <TabsTrigger value="profiles">Profils</TabsTrigger>
          <TabsTrigger value="aux">Diagnostic</TabsTrigger>
          <TabsTrigger value="logs">Logs</TabsTrigger>
        </TabsList>

        <TabsContent
          value="settings"
          className="mt-4 min-h-0 flex-1 space-y-4 overflow-y-auto border-none p-0 pr-1"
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
                  <p class="text-sm font-medium">Overlay diagnostic</p>
                  <p class="text-xs text-muted-foreground">
                    Affiche les détails techniques de détection et de focus.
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
          value="kikimeter"
          className="mt-4 min-h-0 flex-1 space-y-4 overflow-y-auto border-none p-0 pr-1"
        >
          {#if $kikimeter}
            <section
              class="space-y-4 rounded-2xl border border-border/40 bg-black/10 p-4"
            >
              <div class="flex flex-wrap items-start justify-between gap-3">
                <div>
                  <h2 class="text-base font-semibold">Overlay Kikimeter</h2>
                  <p class="text-xs text-muted-foreground">
                    Le compteur reste local et affiche uniquement le combat en cours.
                  </p>
                </div>
                <div class="flex items-center gap-2">
                  <span
                    class={$kikimeter.log_healthy
                      ? "relative grid h-9 w-9 place-items-center rounded-lg bg-emerald-500/10 text-emerald-400"
                      : "relative grid h-9 w-9 place-items-center rounded-lg bg-amber-500/10 text-amber-300"}
                    aria-label={$kikimeter.log_healthy ? "Journal connecté" : "Journal indisponible"}
                    role="status"
                    title={$kikimeter.log_healthy ? "Journal connecté" : "Journal indisponible"}
                  >
                    <UiIcon name="activity" className="h-5 w-5" />
                    <span class="absolute right-1 top-1 h-1.5 w-1.5 rounded-full bg-current" aria-hidden="true"></span>
                  </span>
                  <Switch
                    checked={$kikimeter.config.visible}
                    ariaLabel="Afficher ou masquer le Kikimeter"
                    on:change={(event) =>
                      void handleKikimeterAction(() =>
                        setKikimeterVisible(event.detail),
                      )}
                  />
                </div>
              </div>

              <div class="grid gap-4 md:grid-cols-2">
                <div class="space-y-2">
                  <p class="text-sm font-medium">Mesure affichée</p>
                  <div class="flex flex-wrap gap-2" aria-label="Mesure affichée">
                    {#each KIKIMETER_METRICS as metric}
                      <button
                        type="button"
                        class={`grid h-11 w-11 place-items-center rounded-xl border transition hover:border-primary/70 hover:bg-white/10 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary ${$kikimeter.config.selected_metric === metric.id ? "border-primary bg-primary/10" : "border-border/40 bg-white/5"}`}
                        aria-label={`Afficher : ${metric.label}`}
                        aria-pressed={$kikimeter.config.selected_metric === metric.id}
                        title={metric.label}
                        on:click={() =>
                          void handleKikimeterAction(() => setKikimeterMetric(metric.id))}
                      >
                        <img class="h-6 w-6 object-contain" src={metric.icon} alt="" />
                      </button>
                    {/each}
                  </div>
                </div>
                <div class="space-y-2">
                  <p class="text-sm font-medium">Journal de combat</p>
                  <p class="break-all text-[11px] text-muted-foreground">
                    {$kikimeter.log_path ?? "Détection automatique"}
                  </p>
                  <div class="flex gap-2">
                    <button
                      type="button"
                      class="grid h-10 w-10 place-items-center rounded-xl bg-secondary text-secondary-foreground transition hover:bg-secondary/80 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                      aria-label="Choisir le journal Wakfu"
                      title="Choisir le journal"
                      on:click={chooseKikimeterLog}
                    >
                      <UiIcon name="folder" />
                    </button>
                    <button
                      type="button"
                      class="grid h-10 w-10 place-items-center rounded-xl border border-input text-muted-foreground transition hover:bg-white/10 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                      aria-label="Détecter automatiquement le journal Wakfu"
                      title="Détection automatique"
                      on:click={() =>
                        void handleKikimeterAction(() => setKikimeterLogPath(null))}
                    >
                      <UiIcon name="crosshair" />
                    </button>
                  </div>
                </div>
                <label class="space-y-2" for="kikimeter-opacity-settings">
                  <span class="flex items-center justify-between text-sm font-medium">
                    Opacité <output>{kikimeterOpacity}%</output>
                  </span>
                  <input
                    id="kikimeter-opacity-settings"
                    class="w-full accent-primary"
                    type="range"
                    min="0"
                    max="100"
                    step="1"
                    bind:value={kikimeterOpacity}
                    on:change={() =>
                      void handleKikimeterAction(() =>
                        setKikimeterOpacity(kikimeterOpacity),
                      )}
                  />
                </label>
                <label class="space-y-2" for="kikimeter-scale-settings">
                  <span class="flex items-center justify-between text-sm font-medium">
                    Taille <output>{kikimeterScale}%</output>
                  </span>
                  <input
                    id="kikimeter-scale-settings"
                    class="w-full accent-primary"
                    type="range"
                    min="60"
                    max="140"
                    step="5"
                    bind:value={kikimeterScale}
                    on:change={() =>
                      void handleKikimeterAction(() =>
                        setKikimeterScale(kikimeterScale),
                      )}
                  />
                </label>
              </div>

              <div class="grid gap-3 md:grid-cols-2">
                <div
                  class="flex items-center justify-between rounded-lg border border-border/30 px-3 py-2"
                >
                  <div>
                    <p class="text-sm font-medium">Toujours au premier plan</p>
                    <p class="text-xs text-muted-foreground">Garde l'overlay devant Wakfu.</p>
                  </div>
                  <Checkbox
                    checked={$kikimeter.config.always_on_top}
                    ariaLabel="Garder le Kikimeter au premier plan"
                    on:change={(event) =>
                      void handleKikimeterAction(() =>
                        setKikimeterAlwaysOnTop(event.detail),
                      )}
                  />
                </div>
                <div
                  class="flex items-center justify-between rounded-lg border border-border/30 px-3 py-2"
                >
                  <div>
                    <p class="text-sm font-medium">Clic au travers</p>
                    <p class="text-xs text-muted-foreground">Laisse les clics atteindre le jeu.</p>
                  </div>
                  <Checkbox
                    checked={$kikimeter.config.click_through}
                    ariaLabel="Autoriser le clic au travers"
                    on:change={(event) =>
                      void handleKikimeterAction(() =>
                        setKikimeterClickThrough(event.detail),
                      )}
                  />
                </div>
              </div>

              <div class="flex flex-wrap items-center gap-2 border-t border-border/30 pt-3">
                <button
                  type="button"
                  class="grid h-10 w-10 place-items-center rounded-xl bg-secondary text-secondary-foreground transition hover:bg-secondary/80 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                  aria-label={$kikimeter.snapshot.status === "paused" ? "Reprendre le Kikimeter" : "Mettre le Kikimeter en pause"}
                  title={$kikimeter.snapshot.status === "paused" ? "Reprendre" : "Pause"}
                  on:click={() =>
                    void handleKikimeterAction(() =>
                      setKikimeterPaused($kikimeter?.snapshot.status !== "paused"),
                    )}
                >
                  <UiIcon name={$kikimeter.snapshot.status === "paused" ? "play" : "pause"} />
                </button>
                <button
                  type="button"
                  class="grid h-10 w-10 place-items-center rounded-xl border border-input text-muted-foreground transition hover:bg-white/10 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                  aria-label="Réinitialiser le combat en cours"
                  title="Réinitialiser le combat en cours"
                  on:click={() => void handleKikimeterAction(resetKikimeter)}
                >
                  <UiIcon name="reset" />
                </button>
              </div>
            </section>

            <section
              class="space-y-3 rounded-2xl border border-border/40 bg-black/10 p-4"
            >
              <div>
                <h2 class="text-base font-semibold">Personnages détectés</h2>
                <p class="text-xs text-muted-foreground">
                  Totaux des combats complets observés. Les combats partiels ne sont pas archivés.
                </p>
              </div>

              {#if $kikimeter.history_error}
                <p class="rounded-lg border border-red-400/50 bg-red-500/10 p-3 text-xs text-red-100">
                  {$kikimeter.history_error}
                </p>
              {/if}

              {#if $kikimeter.history.characters.length}
                <div class="space-y-3">
                  {#each $kikimeter.history.characters as character (character.name)}
                    {@const portrait = kikimeterPortrait(character)}
                    <article class="rounded-xl border border-border/30 bg-black/20 p-3">
                      <div class="flex flex-wrap items-center gap-3">
                        <button
                          type="button"
                          class="group relative grid h-12 w-12 shrink-0 place-items-center rounded-xl border border-border/40 bg-white/5 transition hover:border-primary/70 hover:bg-white/10 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                          aria-label={`Choisir la classe de ${character.name}`}
                          title="Choisir la classe"
                          on:click={(event) => void openClassPicker(character.name, event)}
                        >
                          {#if portrait}
                            <img class="h-11 w-11 object-contain" src={portrait} alt="" />
                          {:else}
                            <span class="text-sm font-semibold">{character.name.slice(0, 1)}</span>
                          {/if}
                          <span
                            class="absolute -bottom-1 -right-1 grid h-5 w-5 place-items-center rounded-full border border-border/60 bg-background text-muted-foreground shadow-sm group-hover:text-foreground"
                            aria-hidden="true"
                          ><UiIcon name="spark" className="h-3 w-3" /></span>
                        </button>
                        <div class="min-w-[12rem] flex-1">
                          <p class="text-sm font-semibold">{character.name}</p>
                          <p class="text-xs text-muted-foreground">
                            {KIKIMETER_CLASSES.find((entry) => entry.id === (character.class_override ?? character.detected_breed))?.label ?? "Classe inconnue"}
                            {character.class_override ? " · personnalisée" : " · détectée"}
                          </p>
                        </div>
                        <div class="flex gap-1">
                          <button
                            type="button"
                            class="grid h-9 w-9 place-items-center rounded-lg text-muted-foreground transition hover:bg-white/10 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                            aria-label={`Réinitialiser les statistiques de ${character.name}`}
                            title="Réinitialiser les statistiques"
                            on:click={() => void handleResetKikimeterCharacter(character.name)}
                          >
                            <UiIcon name="reset" className="h-4 w-4" />
                          </button>
                          <button
                            type="button"
                            class="grid h-9 w-9 place-items-center rounded-lg text-red-300 transition hover:bg-red-500/10 hover:text-red-200 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-red-300"
                            aria-label={`Supprimer ${character.name}`}
                            title="Supprimer le personnage et son historique"
                            on:click={() => void handleDeleteKikimeterCharacter(character.name)}
                          >
                            <UiIcon name="trash" className="h-4 w-4" />
                          </button>
                        </div>
                      </div>
                      <dl class="mt-3 grid grid-cols-3 gap-2 text-xs lg:grid-cols-6">
                        {#each KIKIMETER_HISTORY_METRICS as metric}
                          <div
                            class="flex min-w-0 items-center gap-2 rounded-lg bg-white/[0.035] px-2 py-2"
                            title={metric.label}
                          >
                            <dt class="grid h-6 w-6 shrink-0 place-items-center text-muted-foreground">
                              {#if metric.icon}
                                <img class="h-5 w-5 object-contain" src={metric.icon} alt="" />
                              {:else if metric.uiIcon}
                                <UiIcon name={metric.uiIcon} className="h-4 w-4" />
                              {/if}
                              <span class="sr-only">{metric.label}</span>
                            </dt>
                            <dd class="truncate font-medium tabular-nums">{numberFormatter.format(character[metric.id])}</dd>
                          </div>
                        {/each}
                      </dl>
                    </article>
                  {/each}
                </div>
              {:else}
                <p class="text-sm text-muted-foreground">
                  Les personnages apparaîtront dès qu'ils seront détectés dans un combat.
                </p>
              {/if}
            </section>

            {#if classPickerCharacter}
              <div
                class="fixed inset-0 z-50 grid place-items-center bg-black/70 p-6 backdrop-blur-sm"
                role="presentation"
                on:click={handleClassPickerBackdrop}
              >
                <div
                  class="w-full max-w-xl rounded-2xl border border-border/60 bg-background p-4 shadow-2xl"
                  role="dialog"
                  aria-modal="true"
                  aria-labelledby="class-picker-title"
                >
                  <div class="mb-4 flex items-center justify-between gap-3">
                    <div>
                      <h3 id="class-picker-title" class="text-base font-semibold">Classe de {classPickerCharacter}</h3>
                      <p class="text-xs text-muted-foreground">Sélectionnez un visage ou revenez à la détection automatique.</p>
                    </div>
                    <button
                      bind:this={classPickerDialog}
                      type="button"
                      class="grid h-9 w-9 place-items-center rounded-lg text-lg text-muted-foreground hover:bg-white/10 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                      aria-label="Fermer le sélecteur de classe"
                      title="Fermer"
                      on:click={closeClassPicker}
                    >×</button>
                  </div>
                  <div class="grid grid-cols-5 gap-2 sm:grid-cols-7">
                    <button
                      type="button"
                      class={`grid aspect-square place-items-center rounded-xl border border-dashed text-muted-foreground transition hover:border-primary/70 hover:bg-white/10 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary ${selectedClassBreed === null ? "border-primary bg-primary/10" : "border-border/60 bg-white/5"}`}
                      aria-label="Utiliser la classe détectée automatiquement"
                      aria-pressed={selectedClassBreed === null}
                      title="Détection automatique"
                      on:click={() => chooseKikimeterClass(null)}
                    >
                      <svg class="h-6 w-6" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
                        <path d="M12 3v3m0 12v3M3 12h3m12 0h3M5.6 5.6l2.1 2.1m8.6 8.6 2.1 2.1m0-12.8-2.1 2.1m-8.6 8.6-2.1 2.1" />
                        <circle cx="12" cy="12" r="3" />
                      </svg>
                    </button>
                    {#each KIKIMETER_CLASSES as characterClass}
                      <button
                        type="button"
                        class={`grid aspect-square place-items-center overflow-hidden rounded-xl border transition hover:border-primary/70 hover:bg-white/10 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary ${characterClass.id === selectedClassBreed ? "border-primary bg-primary/10" : "border-border/40 bg-white/5"}`}
                        aria-label={`Choisir la classe ${characterClass.label}`}
                        aria-pressed={characterClass.id === selectedClassBreed}
                        title={characterClass.label}
                        on:click={() => chooseKikimeterClass(characterClass.id)}
                      >
                        <img class="h-full w-full object-contain" src={classAsset(characterClass.id) ?? ""} alt="" />
                      </button>
                    {/each}
                  </div>
                </div>
              </div>
            {/if}
          {:else}
            <p class="text-sm text-muted-foreground">Chargement du Kikimeter…</p>
          {/if}
        </TabsContent>

        <TabsContent
          value="profiles"
          className="mt-4 min-h-0 flex-1 space-y-4 overflow-y-auto border-none p-0 pr-1"
        >
          <section
            class="space-y-3 rounded-2xl border border-border/40 bg-black/10 p-4"
          >
            <div class="flex items-center justify-between gap-3">
              <div>
                <h2 class="text-base font-semibold">Profils de détection</h2>
                <p class="text-xs text-muted-foreground">
                  Créez, chargez ou supprimez des profils pour tester différentes
                  configurations.
                </p>
              </div>
            </div>

            <div class="grid gap-4 md:grid-cols-2">
              <div class="space-y-2">
                <label class="text-sm font-medium" for="profile-active">Profil actif</label>
                <p class="text-xs text-muted-foreground">
                  {$config?.active_profile ?? "Aucun"}
                </p>
                <div class="flex items-center gap-2">
                  <input
                    id="profile-active"
                    class="w-full rounded-lg border border-border/40 bg-black/30 px-3 py-2 text-sm text-foreground"
                    placeholder="Nom du profil"
                    bind:value={profileName}
                  />
                  <Button size="sm" on:click={() => handleSaveProfile(profileName)}>
                    Sauver
                  </Button>
                </div>
                <p class="text-[11px] text-muted-foreground">
                  Sauvegarde ou écrase le profil indiqué avec les réglages actuels.
                </p>
              </div>

              <div class="space-y-2">
                <label class="text-sm font-medium" for="profile-list">Profils disponibles</label>
                <div
                  id="profile-list"
                  class="space-y-2 rounded-lg border border-border/40 bg-black/20 p-2 text-sm"
                >
                  {#if $config?.detection_profiles && $config.detection_profiles.length > 0}
                    {#each $config.detection_profiles as profile (profile.name)}
                      <div
                        class="flex items-center justify-between rounded-md px-2 py-1 hover:bg-white/5"
                      >
                        <div class="text-xs">
                          <p class="font-semibold">{profile.name}</p>
                          <p class="text-[11px] text-muted-foreground">
                            Match Threshold: {(profile.detection?.match_threshold ?? 0.1).toFixed(2)}
                          </p>
                        </div>
                        <div class="flex gap-2">
                          <Button
                            size="sm"
                            variant="secondary"
                            on:click={() => handleLoadProfile(profile.name)}
                          >
                            Charger
                          </Button>
                          <Button
                            size="sm"
                            variant="ghost"
                            on:click={() => handleDeleteProfile(profile.name)}
                          >
                            Suppr
                          </Button>
                        </div>
                      </div>
                    {/each}
                  {:else}
                    <p class="text-xs text-muted-foreground">Aucun profil.</p>
                  {/if}
                </div>
              </div>
            </div>
          </section>

          <section
            class="space-y-3 rounded-2xl border border-border/40 bg-black/10 p-4"
          >
            <div class="flex items-center justify-between gap-3">
              <div>
                <h2 class="text-base font-semibold">Détection (profil)</h2>
                <p class="text-xs text-muted-foreground">
                  Active ou désactive la détection PASS et l&apos;OCR pour ce profil.
                </p>
              </div>
              <div class="flex items-center gap-2">
                <label class="flex items-center gap-1 text-xs text-muted-foreground">
                  <input
                    type="checkbox"
                    class="h-4 w-4"
                    checked={passDetectionEnabled}
                    on:change={(event) =>
                      handlePassDetectionToggle(checkboxValue(event))
                    }
                  />
                  <span>PASS</span>
                </label>
                <input
                  type="checkbox"
                  class="h-4 w-4"
                  checked={ocrEnabled}
                  on:change={(event) => handleOcrToggle(checkboxValue(event))}
                />
                <span class="text-xs text-muted-foreground">OCR nom</span>
              </div>
            </div>
            <div class="grid gap-3 md:grid-cols-3">
              <div class="space-y-1">
                <p class="text-xs font-medium">Intervalle de détection (ms)</p>
                <input
                  type="number"
                  min="200"
                  max="2000"
                  step="50"
                  class="w-full rounded-lg border border-border/40 bg-black/30 px-3 py-2 text-xs text-foreground"
                  value={scanInterval}
                  on:change={(event) => handleScanIntervalChange(inputValue(event))}
                />
                <p class="text-[11px] text-muted-foreground">
                  Pause minimale entre deux cycles. Limite sûre&nbsp;: 200&nbsp;ms, sans rattrapage des cycles manqués.
                </p>
              </div>
              <div class="space-y-1">
                <p class="text-xs font-medium">Fréquence OCR (ms)</p>
                <input
                  type="number"
                  min="50"
                  max="2000"
                  step="10"
                  class="w-full rounded-lg border border-border/40 bg-black/30 px-3 py-2 text-xs text-foreground"
                  value={ocrSampleInterval}
                  on:input={(event) =>
                    handleOcrSampleIntervalChange(inputValue(event))
                  }
                />
                <p class="text-[11px] text-muted-foreground">
                  Intervalle entre chaque scan du nom (par défaut 100 ms).
                </p>
              </div>
              <div class="space-y-1">
                <p class="text-xs font-medium">Confirmations nécessaires</p>
                <input
                  type="number"
                  min="1"
                  max="10"
                  step="1"
                  class="w-full rounded-lg border border-border/40 bg-black/30 px-3 py-2 text-xs text-foreground"
                  value={ocrConfirmations}
                  on:input={(event) =>
                    handleOcrConfirmationsChange(inputValue(event))
                  }
                />
                <p class="text-[11px] text-muted-foreground">
                  Nombre de lectures identiques avant de valider un nouveau nom (par défaut 5).
                </p>
              </div>
            </div>
          </section>

          <section
            class="space-y-3 rounded-2xl border border-border/40 bg-black/10 p-4"
          >
            <div class="flex items-center justify-between gap-3">
              <div>
                <h2 class="text-base font-semibold">Match Threshold</h2>
                <p class="text-xs text-muted-foreground">
                  Ajuste la tolérance de similarité du template PASS (0 = strict, 1 = très tolérant).
                </p>
              </div>
            </div>
            <div class="flex flex-col gap-3 md:flex-row md:items-center">
              <input
                type="range"
                min="0"
                max="1"
                step="0.01"
                value={matchThreshold}
                on:input={(event) => handleMatchThresholdChange(inputValue(event))}
                class="w-full md:w-2/3"
              />
              <div class="flex items-center gap-2">
                <input
                  type="number"
                  min="0"
                  max="1"
                  step="0.01"
                  class="w-24 rounded-lg border border-border/40 bg-black/30 px-3 py-2 text-sm text-foreground"
                  value={matchThresholdDisplay}
                  on:input={(event) => handleMatchThresholdChange(inputValue(event))}
                />
                <span class="text-xs text-muted-foreground">Actif</span>
              </div>
            </div>
          </section>

          <section
            class="space-y-3 rounded-2xl border border-border/40 bg-black/10 p-4"
          >
            <div class="flex items-center justify-between gap-3">
              <div>
                <h2 class="text-base font-semibold">Taille du template PASS</h2>
                <p class="text-xs text-muted-foreground">
                  Choisissez la taille de la capture du bouton PASS (recalibrée automatiquement).
                </p>
              </div>
            </div>
            <div class="flex flex-col gap-3 md:flex-row md:items-center">
              <div class="flex flex-wrap gap-2">
                {#each [12, 32, 64, 128, 256] as size}
                  <Button
                    size="sm"
                    variant={templateSize === size ? "secondary" : "outline"}
                    on:click={() => handleTemplateSizeChange(size)}
                  >
                    {size}px
                  </Button>
                {/each}
              </div>
              <div class="flex items-center gap-2">
                <input
                  type="number"
                  min="12"
                  max="256"
                  step="1"
                  class="w-24 rounded-lg border border-border/40 bg-black/30 px-3 py-2 text-sm text-foreground"
                  bind:value={templateSize}
                  on:input={() => handleTemplateSizeChange(templateSize)}
                />
                <span class="text-xs text-muted-foreground">Actif</span>
              </div>
            </div>
          </section>

          <section
            class="space-y-3 rounded-2xl border border-border/40 bg-black/10 p-4"
          >
            <div class="flex items-center justify-between gap-3">
              <div>
                <h2 class="text-base font-semibold">Calibration des zones (profil)</h2>
                <p class="text-xs text-muted-foreground">
                  Ajuste PASS, le nom actif, la timeline et PA/PM. Chaque région est sauvée dans le profil actif.
                </p>
                <p class="text-[11px] text-muted-foreground">
                  Le marqueur Boutique reste une heuristique automatique avec une zone de secours interne.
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
                <p class="text-xs text-muted-foreground">
                  Nom: {nameRegionText($config?.detection?.player_name_region ?? null)}
                </p>
                <p class="text-xs text-muted-foreground">
                  Timeline: {passRegionText($config?.detection?.timeline_region ?? null)}
                </p>
                <p class="text-xs text-muted-foreground">
                  PA/PM: {passRegionText($config?.detection?.pa_pm_region ?? null)}
                </p>
              </div>
              <div class="flex gap-2">
                <Button size="sm" variant="secondary" on:click={copyPassRegion}
                  >Copier PASS</Button
                >
                <Button
                  size="sm"
                  variant="ghost"
                  on:click={resetPassRegion}
                  disabled={!$config?.detection?.pass_region}
                >
                  Réinitialiser PASS
                </Button>
              </div>
            </div>
          </section>
        </TabsContent>

        <TabsContent
          value="aux"
          className="mt-4 min-h-0 flex-1 space-y-4 overflow-y-auto border-none p-0 pr-1"
        >
          <section
            class="space-y-3 rounded-2xl border border-border/40 bg-black/10 p-4"
          >
            <div class="flex items-center justify-between gap-3">
              <div>
                <h2 class="text-base font-semibold">Affichage overlay</h2>
                <p class="text-xs text-muted-foreground">
                  Contrôle ce qui s'affiche dans la fenêtre auxiliaire.
                </p>
              </div>
            </div>

            <div class="grid gap-3 md:grid-cols-2">
              <label class="flex items-center gap-2 text-sm">
                <input
                  type="checkbox"
                  class="h-4 w-4"
                  checked={showCheckFlash}
                  on:change={(event) => handleAuxToggle('flash', checkboxValue(event))}
                />
                <span>Flash de vérification</span>
              </label>
              <label class="flex items-center gap-2 text-sm">
                <input
                  type="checkbox"
                  class="h-4 w-4"
                  checked={showFightFlag}
                  on:change={(event) => handleAuxToggle('fight', checkboxValue(event))}
                />
                <span>État Fight</span>
              </label>
              <label class="flex items-center gap-2 text-sm">
                <input
                  type="checkbox"
                  class="h-4 w-4"
                  checked={showPassFlag}
                  on:change={(event) => handleAuxToggle('pass', checkboxValue(event))}
                />
                <span>État Pass</span>
              </label>
              <label class="flex items-center gap-2 text-sm">
                <input
                  type="checkbox"
                  class="h-4 w-4"
                  checked={showPassSimilarity}
                  on:change={(event) => handleAuxToggle('similarity', checkboxValue(event))}
                />
                <span>Seuil (similarité)</span>
              </label>
              <label class="flex items-center gap-2 text-sm">
                <input
                  type="checkbox"
                  class="h-4 w-4"
                  checked={showPassPreview}
                  on:change={(event) => handleAuxToggle('preview', checkboxValue(event))}
                />
                <span>Vignette PASS</span>
              </label>
              <label class="flex items-center gap-2 text-sm">
                <input
                  type="checkbox"
                  class="h-4 w-4"
                  checked={showNameOcr}
                  on:change={(event) => handleAuxToggle('name', checkboxValue(event))}
                />
                <span>Texte OCR</span>
              </label>
              <label class="flex items-center gap-2 text-sm">
                <input
                  type="checkbox"
                  class="h-4 w-4"
                  checked={showOcrDebug}
                  on:change={(event) => handleAuxToggle('ocr_debug', checkboxValue(event))}
                />
                <span>Compteur OCR</span>
              </label>
            </div>
          </section>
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
