<script lang="ts">
  import { ALERTS } from "$lib/souffleur";
  import type { AlertKind, SouffleurConfig } from "$lib/types";
  import { setSouffleur } from "$lib/api";
  import { ocrStatusText } from "$lib/turn-method";
  import { turnFollowText } from "$lib/turn-follow";
  import { route, writeRoute, visibleTabs, type TabId } from "$lib/route";
  import { logLocationLines } from "$lib/log-location";
  import { deferWithUndo, pendingRemovals } from "$lib/undo";
  import { describeEvent, describeLogLine } from "$lib/journal";
  import { enter, countTo } from "$lib/motion";
  import { buildLabel } from "$lib/build-version";
  import KikiHead from "./KikiHead.svelte";
  import Setup from "./Setup.svelte";
  import type { SetupStepId } from "$lib/setup";
  import { onMount, tick } from "svelte";
  import { open as openDialog } from "@tauri-apps/api/dialog";
  import { open as openExternal } from "@tauri-apps/api/shell";
  import { appWindow } from "@tauri-apps/api/window";
  import Button from "$lib/components/ui/button/Button.svelte";
  import UiIcon from "$lib/components/UiIcon.svelte";
  import Switch from "$lib/components/ui/switch/Switch.svelte";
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
    turnFollow,
    runtime,
    logs,
    lastEvent,
    ready,
    auxVisible,
    kikimeter,
    initAppState,
  } from "$lib/stores/app";
  import type {
    CaptureRegion,
    TurnMethod,
    KikimeterEncounterHistory,
    KikimeterPlayer,
    KikimeterStatePayload,
    NotificationPosition,
    PermissionState,
    Theme,
  } from "$lib/types";
  import {
    setTurnMethod, openCalibrationWindow, savePassRegion, setMatchThreshold, setTemplateSize, setPassDetectionEnabled, setScanInterval, setOcrSampleInterval, setOcrConfirmations, setOcrEnabled, saveProfile, loadProfile, deleteProfile,
    copySoundFile,
    focusWindow,
    openPermissionSettings,
    setNotificationPosition,
    setTheme,
    setFollowTurn,
    toggleNotify,
    toggleNotifyEnd,
    toggleSound,
    setAuxVisible,
    getKikimeterState,
    setKikimeterVisible,
    setKikimeterAlwaysOnTop,
    setKikimeterCharacterClass,
    setKikimeterCharacterAppearance,
    setKikimeterClickThrough,
    setKikimeterLogPath,
    setKikimeterMetric,
    setKikimeterOpacity,
    setKikimeterPaused,
    setKikimeterScale,
    resetKikimeter,
    clearKikimeterFightHistory,
    resetKikimeterCharacter,
    deleteKikimeterCharacter,
  } from "$lib/api";
  import {
    classAsset,
    resolveAppearance,
    HEAD_MANIFEST,
    KIKIMETER_CLASSES,
    KIKIMETER_COMPARISON_METRICS,
    KIKIMETER_METRICS,
    historyMetricValue,
    maximumMetricValues,
    metricValue,
    newestEncounters,
    percentOfMax,
    rankPlayers,
    storedValueChanges,
    toggleHistoryMetric,
    toggleHistorySelection,
  } from "$lib/kikimeter";
  import type { KikimeterHistoryMetric } from "$lib/kikimeter";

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
      "Autorisez WakFocus dans Confidentialité > Enregistrement de l'écran pour utiliser l'OCR.",
    accessibility_required:
      "Autorisez WakFocus dans Confidentialité > Accessibilité pour changer de fenêtre.",
    unknown:
      "Autorisez WakFocus dans Confidentialité > Accessibilité pour changer de fenêtre.",
  };

  $: method = $config?.turn_method ?? "journal";
  $: activeTab = visibleTabs(method).includes($route.tab) ? $route.tab : "parametres";
  $: visibleProfiles = ($config?.detection_profiles ?? []).filter(profile => !$pendingRemovals.has(`profile:${profile.name}`));
  $: ocrView = $runtime && $config ? ocrStatusText($runtime, $config) : null;
  let souffleurSaving = false;
  async function changeSouffleur(change: Partial<Pick<SouffleurConfig, 'enabled' | 'voice' | 'click_through' | 'alerts' | 'hunted'>>) {
    if (!$config || souffleurSaving) return;
    const previous = $config.souffleur;
    const next = { ...previous, ...change };
    souffleurSaving = true;
    config.update(current => current ? { ...current, souffleur: next } : current);
    try { config.set(await setSouffleur(next.enabled, next.voice, next.click_through, next.alerts, next.hunted)); }
    catch (error) {
      config.update(current => current ? { ...current, souffleur: previous } : current);
      toast({ title: "Le réglage n’a pas pu être enregistré", description: String(error), variant: "error" });
    }
    finally { souffleurSaving = false; }
  }
  function toggleSouffleurAlert(kind: AlertKind, checked: boolean) {
    const alerts = $config?.souffleur.alerts ?? [];
    void changeSouffleur({ alerts: checked ? [...alerts, kind] : alerts.filter(alert => alert !== kind) });
  }

  async function changeMethod(method: TurnMethod) {
    try { config.set(await setTurnMethod(method)); closeSetup(); }
    catch (error) { toast({ title: "Le réglage n’a pas pu être enregistré", description: String(error), variant: "error" }); await tick(); document.querySelectorAll<HTMLInputElement>('input[name="turn-method"]').forEach(input => { input.checked = input.value === ($config?.turn_method ?? "journal"); }); }
  }
  // Sans fenêtre de jeu ouverte, il est normal de ne rien recevoir.
  $: signalAwaited = method === "journal" && !!$config?.follow_turn && $turnFollow?.signal === "missing" && !!$runtime?.windows.length;
  $: permissionAwaited = !!$runtime && $runtime.permission !== "granted" && (method === "ocr" || $runtime.permission !== "screen_recording_required");
  $: pendingCount = Number(permissionAwaited) + Number(!!$kikimeter && !$kikimeter.log_healthy) + Number(signalAwaited);
  $: activeWindow = $runtime?.windows.find(window => window.is_player_turn);
  $: fightActive = !!$kikimeter && ["active", "partial", "paused"].includes($kikimeter.snapshot.status);
  $: fightPlayers = $kikimeter?.snapshot.players ?? [];
  const fightMetrics: {label: string; field: 'damage_dealt' | 'healing' | 'damage_received'}[] = [{label: 'Dégâts infligés', field: 'damage_dealt'}, {label: 'Soins', field: 'healing'}, {label: 'Dégâts reçus', field: 'damage_received'}];
  const historyFigures: {label: string; field: 'damage_dealt' | 'healing' | 'shields'}[] = [{label: 'Dégâts infligés', field: 'damage_dealt'}, {label: 'Soins', field: 'healing'}, {label: 'Armure donnée', field: 'shields'}];
  function historyColour(id: KikimeterHistoryMetric): string {
    return ({ damage_dealt: 'dealt', damage_received: 'received', healing: 'healing', shields: 'shields' } as Record<string, string>)[id] ?? 'dealt';
  }
  function selectTab(event: CustomEvent<string>) { writeRoute({ tab: event.detail as TabId }); }
  const formatCount = (value: number) => numberFormatter.format(Math.round(value));
  let animatedTab = "";
  $: if (activeTab !== animatedTab && $ready) {
    animatedTab = activeTab;
    const keepTabFocus = document.activeElement?.getAttribute('role') === 'tab';
    void tick().then(() => {
      const panel = document.getElementById(`panel-${activeTab}`);
      if (panel?.children.length) enter(panel.children);
      if (keepTabFocus) document.getElementById(`tab-${activeTab}`)?.focus();
    });
  }
  async function copyJournal() {
    try { await navigator.clipboard.writeText($logs.join("\n")); toast({ title: "Journal copié", variant: "success" }); }
    catch (error) { toast({ title: "Le journal n'a pas pu être copié", description: String(error), variant: "error" }); }
  }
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
  let setupOpen = false;
  let startupConsidered = false;
  let setupInitialStep: SetupStepId | null = null;
  let setupOpener: HTMLElement | null = null;
  $: if ($ready && $config && !startupConsidered) {
    startupConsidered = true;
    if ($config.setup_done === false && method === 'journal') openSetup();
  }
  function openSetup(step: SetupStepId | null = null) {
    setupOpener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    setupInitialStep = step;
    setupOpen = true;
  }
  function closeSetup() {
    if (!setupOpen) return;
    setupOpen = false;
    void tick().then(() => setupOpener?.focus());
  }
  function inertWhenOpen(node: HTMLElement, open: boolean) {
    node.inert = open;
    return { update(value: boolean) { node.inert = value; } };
  }
  $: signalView = $turnFollow ? turnFollowText($turnFollow) : null;
  async function changeFollow(enabled: boolean) {
    try { const result = await setFollowTurn(enabled); turnFollow.set(result); config.update(current => current ? { ...current, follow_turn: result.enabled } : current); if (method === "journal" && enabled && result.signal === "missing") openSetup(); }
    catch (error) { toast({ title: "Le réglage n’a pas pu être enregistré", description: String(error), variant: "error" }); }
  }
  function showInstructions() { openSetup('java'); }
  let kikimeterOpacity = 42;
  let kikimeterScale = 100;
  let classPickerCharacter: string | null = null;
  let appearanceDraft: { sex: "male" | "female" | null; hair_color: string | null; skin_color: string | null } = { sex: null, hair_color: null, skin_color: null };
  let appearanceQueue: Promise<void> = Promise.resolve();
  $: pickerCharacter = $kikimeter?.history.characters.find(character => character.name === classPickerCharacter);
  $: pickerBreed = pickerCharacter?.class_override ?? pickerCharacter?.detected_breed ?? null;
  $: pickerAppearance = resolveAppearance(pickerBreed, appearanceDraft);
  $: colourRows = [
    { field: "hair_color" as const, label: "Cheveux", value: pickerAppearance?.hair },
    { field: "skin_color" as const, label: "Peau", value: pickerAppearance?.skin },
  ];

  let classPickerDialog: HTMLButtonElement | null = null;
  let classPickerTrigger: HTMLButtonElement | null = null;
  let statisticsQuery = "";
  let statisticsView: "characters" | "fights" = "characters";
  $: selectedStatisticsEncounterId = $route.tab === "statistiques" ? $route.combat ?? null : null;
  $: if ($route.tab === "statistiques" && $route.combat !== undefined) statisticsView = "fights";
  let selectedStatisticsMetrics: KikimeterHistoryMetric[] =
    KIKIMETER_COMPARISON_METRICS.map((metric) => metric.id);
  let statisticsPerFight = false;
  let statisticsSelectionInitialized = false;
  let selectedStatisticsCharacters: string[] = [];
  const numberFormatter = new Intl.NumberFormat("fr-FR");
  const statisticsIcons = {
    fights: "/assets/kikimeter/counts/fights.png",
    eliminations: "/assets/kikimeter/counts/eliminations.png",
    sufferedKo: "/assets/kikimeter/counts/suffered-ko.png",
    reset: "/assets/kikimeter/counts/reset.png",
  } as const;

  $: selectedClassBreed =
    $kikimeter?.history.characters.find(
      (character) => character.name === classPickerCharacter,
    )?.class_override ?? null;
  $: statisticsCharacters = ($kikimeter?.history.characters ?? []).filter(character => !$pendingRemovals.has(`character:${character.name}`));
  $: statisticsEncounters = $pendingRemovals.has("history") ? [] : newestEncounters($kikimeter?.history.encounters ?? []);
  $: selectedStatisticsEncounter = statisticsEncounters.find(
    (encounter) => encounter.id === selectedStatisticsEncounterId,
  ) ?? null;
  $: selectedStatisticsEncounterPlayers = selectedStatisticsEncounter
    ? rankPlayers(
        selectedStatisticsEncounter.players,
        $kikimeter?.config.selected_metric ?? "dealt",
      )
    : [];
  $: statisticsEncounterMaximums = maximumMetricValues(selectedStatisticsEncounterPlayers);
  $: if (!statisticsSelectionInitialized && statisticsCharacters.length > 0) {
    selectedStatisticsCharacters = statisticsCharacters
      .slice(0, 4)
      .map((character) => character.name);
    statisticsSelectionInitialized = true;
  }
  $: filteredStatisticsCharacters = [...statisticsCharacters]
    .filter((character) =>
      character.name.toLocaleLowerCase("fr").includes(
        statisticsQuery.trim().toLocaleLowerCase("fr"),
      ),
    )
    .sort((left, right) => left.name.localeCompare(right.name));
  $: visibleStatisticsMetrics = KIKIMETER_COMPARISON_METRICS.filter((metric) =>
    selectedStatisticsMetrics.includes(metric.id),
  );
  $: comparedStatisticsCharacters = statisticsCharacters.filter((character) =>
      selectedStatisticsCharacters.includes(character.name),
  );
  $: statisticsMaximum = Math.max(
    0,
    ...comparedStatisticsCharacters.flatMap((character) =>
      visibleStatisticsMetrics.map((metric) =>
        historyMetricValue(character, metric.id, statisticsPerFight),
      ),
    ),
  );
  $: selectedStatisticsFights = comparedStatisticsCharacters.reduce(
    (total, character) => total + character.fights,
    0,
  );
  $: selectedStatisticsDamage = comparedStatisticsCharacters.reduce(
    (total, character) => total + character.damage_dealt,
    0,
  );
  $: selectedStatisticsEliminations = comparedStatisticsCharacters.reduce(
    (total, character) => total + character.eliminations,
    0,
  );
  $: selectedStatisticsKos = comparedStatisticsCharacters.reduce(
    (total, character) => total + character.suffered_kos,
    0,
  );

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

  const opacityChange = storedValueChanges<number>();
  const scaleChange = storedValueChanges<number>();
  // Snapshots arrive during fights; only a changed stored value moves the sliders.
  $: {
    const opacity = opacityChange($kikimeter?.config?.opacity);
    if (opacity !== undefined) kikimeterOpacity = opacity;
  }
  $: {
    const scale = scaleChange($kikimeter?.config?.scale);
    if (scale !== undefined) kikimeterScale = scale;
  }

  async function handleToggle(action: () => Promise<unknown>) {
    try {
      await action();
    } catch (err) {
      toast({ title: "Le réglage n’a pas pu être enregistré", description: String(err), variant: "error" });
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
    const previous = $config;
    if (previous) config.set({ ...previous, theme: value as Theme });
    try {
      config.set(await setTheme(value as Theme));
    } catch (err) {
      if (previous) config.set(previous);
      toast({ title: "Le réglage n’a pas pu être enregistré", description: String(err), variant: "error" });
    }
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


  function inputValue(event: Event) {
    return (event.currentTarget as HTMLInputElement).value;
  }

  async function handleAuxVisibility(next: boolean) {
    auxVisible.set(next);
    await handleToggle(() => setAuxVisible(next));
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
        title: "Le calibrateur n’a pas pu être ouvert",
        description: String(err),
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
        title: "La région n’a pas pu être copiée",
        description: String(err),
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

  async function handleSaveProfile(name?: string) {
    const target = (name ?? profileName).trim();
    if (!target) {
      toast({ title: "Nom de profil requis", variant: "error" });
      return;
    }
    try {
      config.set(await saveProfile(target));
      profileName = target;
      toast({ title: "Profil enregistré", variant: "success" });
    } catch (error) { toast({ title: "Le profil n’a pas pu être enregistré", description: String(error), variant: "error" }); }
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
    deferWithUndo({ key: `profile:${target}`, message: `Profil « ${target} » supprimé`, run: async () => {
      await handleToggle(async () => { config.set(await deleteProfile(target)); });
      if (profileName === target) profileName = $config?.active_profile ?? "";
    } });
  }

  async function handleKikimeterAction(
    action: () => Promise<KikimeterStatePayload>,
  ) {
    try {
      const payload = await action();
      kikimeter.set(payload);
      return payload;
    } catch (error) {
      try {
        kikimeter.set(await getKikimeterState());
      } catch {
        // Keep the last authoritative snapshot when the backend is unavailable.
      }
      toast({ title: "L’action sur le Kikimeter a échoué", description: String(error), variant: "error" });
      return null;
    }
  }

  async function detectKikimeterLog() {
    const result = await handleKikimeterAction(() => setKikimeterLogPath(null));
    if (!result) return;
    if (result.log_healthy && result.log_path) {
      toast({ title: "Journal trouvé", description: result.log_path, variant: "success" });
    } else {
      const location = result.expected_log_path ? `Emplacement habituel : ${result.expected_log_path}. ` : "";
      toast({ title: "Aucun journal trouvé", description: `${location}Lancez Wakfu une fois, puis réessayez.`, variant: "error" });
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
    const character = $kikimeter?.history.characters.find(c => c.name === name);
    appearanceDraft = { sex: character?.sex ?? null, hair_color: character?.hair_color ?? null, skin_color: character?.skin_color ?? null };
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
    appearanceQueue = appearanceQueue.then(async () => { await handleKikimeterAction(() => setKikimeterCharacterClass(name, breed)); });
  }

  function saveAppearance() {
    const name = classPickerCharacter;
    if (!name) return;
    const appearance = { ...appearanceDraft };
    appearanceQueue = appearanceQueue.then(async () => { await handleKikimeterAction(() => setKikimeterCharacterAppearance(name, appearance)); });
  }
  function updateAppearance(field: "sex" | "hair_color" | "skin_color", value: string | null, save = true) {
    appearanceDraft = { ...appearanceDraft, [field]: value };
    if (save) saveAppearance();
  }

  async function handleResetKikimeterCharacter(name: string) {
    deferWithUndo({ key: `reset:${name}`, message: `Statistiques de « ${name} » remises à zéro`, run: async () => { await handleKikimeterAction(() => resetKikimeterCharacter(name)); } });
  }

  async function handleDeleteKikimeterCharacter(name: string) {
    deferWithUndo({ key: `character:${name}`, message: `Fiche de « ${name} » supprimée`, run: async () => {
      await handleKikimeterAction(() => deleteKikimeterCharacter(name));
      selectedStatisticsCharacters = selectedStatisticsCharacters.filter(candidate => candidate !== name);
    } });
  }

  async function handleClearKikimeterFightHistory() {
    if (!statisticsEncounters.length) return;
    deferWithUndo({ key: "history", message: "Combats archivés effacés", run: async () => {
      await handleKikimeterAction(clearKikimeterFightHistory);
      selectedStatisticsEncounterId = null;
    } });
  }

  function toggleStatisticsCharacter(name: string) {
    selectedStatisticsCharacters = toggleHistorySelection(
      selectedStatisticsCharacters,
      name,
    );
  }

  function toggleStatisticsMetric(metric: KikimeterHistoryMetric) {
    selectedStatisticsMetrics = toggleHistoryMetric(
      selectedStatisticsMetrics,
      metric,
    );
  }

  function fightCharacter(player: KikimeterPlayer) {
    const normalized = player.name.trim().toLocaleLowerCase("fr-FR");
    return statisticsCharacters.find(candidate => candidate.name.trim().toLocaleLowerCase("fr-FR") === normalized);
  }

  function encounterDate(encounter: KikimeterEncounterHistory) {
    return new Intl.DateTimeFormat("fr-FR", {
      day: "2-digit",
      month: "short",
      year: "numeric",
      hour: "2-digit",
      minute: "2-digit",
    }).format(encounter.completed_at_ms);
  }
</script>

<svelte:window on:keydown={handleClassPickerKeydown} />

<div class="h-screen w-full overflow-hidden bg-transparent text-foreground">
  <div
    class="flex h-full min-h-0 flex-col overflow-hidden rounded-xl border border-border bg-background text-foreground"
    use:inertWhenOpen={setupOpen}
  >
    <header
      class="titlebar flex items-center justify-between py-1.5 pl-4 pr-2"
      data-tauri-drag-region
    >
      <div class="flex items-center gap-3">
        <img
          class="h-7 w-7 shrink-0 object-contain drop-shadow-[0_5px_14px_rgba(36,190,208,0.2)]"
          src="/assets/brand/wakfocus-mark.png"
          alt=""
          aria-hidden="true"
        />
        <div>
          <p class="font-display text-base font-bold leading-5">WakFocus</p>
          <p class="text-[11px] leading-3 text-muted-foreground">
            {!$runtime ? "État des fenêtres non mesuré" : $runtime.windows.length ? `${$runtime.windows.length} fenêtre${$runtime.windows.length > 1 ? "s" : ""} Wakfu${activeWindow ? ` · tour de ${activeWindow.character_name}` : ""}` : "Aucune fenêtre Wakfu détectée"}
          </p>
        </div>
      </div>
      <div class="title-buttons flex gap-1" data-tauri-drag-region={false} data-compact-targets>
        <button type="button" class="title-btn grid h-7 w-7 place-items-center rounded-md" aria-label="Réduire la fenêtre" on:click={() => appWindow.minimize()}><svg aria-hidden="true" width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M2 6h8" /></svg></button>
        <button type="button" class="title-btn title-close grid h-7 w-7 place-items-center rounded-md" aria-label="Fermer la fenêtre" on:click={() => appWindow.close()}><svg aria-hidden="true" width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M2 2l8 8M10 2L2 10" /></svg></button>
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
        on:change={selectTab}
        className="min-h-0 flex-1 overflow-hidden !gap-0"
      >
        <TabsList ariaLabel="Sections de WakFocus">
          <TabsTrigger value="parametres" badge={pendingCount}>Paramètres</TabsTrigger>
          <TabsTrigger value="kikimeter">Kikimeter</TabsTrigger>
          <TabsTrigger value="souffleur">Souffleur</TabsTrigger>
          <TabsTrigger value="statistiques">Statistiques</TabsTrigger>
          {#if visibleTabs(method).includes("ocr")}<TabsTrigger value="ocr">OCR</TabsTrigger>{/if}
          <TabsTrigger value="diagnostic">Diagnostic</TabsTrigger>
          <TabsTrigger value="journal">Journal</TabsTrigger>
        </TabsList>

        {#if permissionAwaited || ($kikimeter && !$kikimeter.log_healthy)}
          <section class="todo mx-4" aria-label="En attente de vous">
            <h2>En attente de vous</h2>
            {#if $runtime && permissionAwaited}
              <div><p>{permissionCopy[$runtime.permission]}</p><Button on:click={() => $runtime && handlePermissionLink($runtime.permission)}>Ouvrir les Préférences Système</Button></div>
            {/if}
            {#if $kikimeter && !$kikimeter.log_healthy}
              <div><p>Le journal Wakfu est indisponible : les combats ne peuvent pas être suivis.</p><Button on:click={chooseKikimeterLog}>Choisir le journal</Button></div>
            {/if}
          </section>
        {/if}
        <TabsContent value="parametres" className="min-h-0 flex-1 space-y-4 overflow-y-auto border-none px-4 pb-1 pt-4">
          <section class="now">
            <div class="now-heading"><h2 class="section-title">Maintenant</h2>
              {#if signalAwaited}
                <div class="attention"><strong>En attente de vous :</strong> le signal du tour n'est pas reçu. <Button size="sm" on:click={showInstructions}>Voir les instructions</Button></div>
              {/if}
            </div>
            <div class="now-grid">
              {#if !$runtime}<div class="fig"><span class="fig-label">Fenêtres Wakfu</span><strong>non mesuré</strong></div>
              {:else if !$runtime.windows.length}<div class="fig"><strong>Aucune fenêtre Wakfu détectée</strong></div>
              {:else}
                {#each $runtime.windows as window (window.handle)}
                  <div class:turn={window.is_player_turn} class="fig win-tile">
                    <strong class="font-display">{window.character_name}</strong>
                    <span class="fig-label">{window.is_player_turn ? "Votre tour" : "En attente"}</span>
                    <Button size="sm" variant="outline" on:click={() => handleFocusRequest(window.handle)}>Mettre au premier plan</Button>

                  </div>
                {/each}
              {/if}
              {#if fightActive}
                {#each fightMetrics as metric}
                  <div class="fig"><span class="fig-label">{metric.label}</span><strong class="figure num" use:countTo={{ value: fightPlayers.reduce((sum, player) => sum + player[metric.field], 0), format: formatCount }}></strong><span class="fig-label">par l’équipe</span></div>
                {/each}
              {:else}<div class="fig"><span class="fig-label">Combat en cours</span><strong>{!$kikimeter ? "non mesuré" : "Aucun combat en cours"}</strong></div>{/if}
              <div class="fig"><span class="fig-label">Journal Wakfu</span><strong>{$kikimeter ? ($kikimeter.log_healthy ? "Lu" : "Indisponible") : "non mesuré"}</strong><span class="fig-label" title={$kikimeter?.log_path ?? "Détection automatique"}>{$kikimeter?.log_path ? "Emplacement défini" : "Détection automatique"}</span></div>
            </div>
            {#if $lastEvent}<p class="mt-3 text-xs text-muted-foreground">Dernier événement : {describeEvent($lastEvent.kind, $lastEvent.character_name ?? "")}</p>{/if}
          </section>
          <div class="settings-grid">
            <section class="settings-card"><h2 class="section-title">Quand c'est mon tour</h2>
              <div class="setting-row"><span><strong>Suivre le tour</strong><small>Amène au premier plan la fenêtre du personnage dès que son tour commence.</small></span><Switch ariaLabel="Suivre le tour" checked={$config?.follow_turn ?? false} on:change={(event) => changeFollow(event.detail)} /></div>
              <div class="method-row"><div><strong>Méthode de détection</strong><small>{method === "journal" ? "Par défaut. Lit le début de chaque tour dans le journal de Wakfu." : "En secours. Regarde l'écran pendant que Wakfu est au premier plan."}</small></div><div class="method-options" role="radiogroup" aria-label="Méthode de détection">{#each ["journal", "ocr"] as option}<label><input type="radio" name="turn-method" value={option} checked={method === option} on:change={() => changeMethod(option === 'ocr' ? 'ocr' : 'journal')} /><span>{option === "journal" ? "Journal du jeu" : "OCR"}</span></label>{/each}</div></div>
              {#if method === "ocr" && ocrView}<p class="signal" role="status"><span class={`signal-dot ${ocrView.tone}`}></span>{ocrView.text}</p><button type="button" class="instruction-summary" on:click={() => writeRoute({tab: "ocr"})}>Régler l'OCR</button>{/if}
              {#if method === "journal" && $turnFollow && ($config?.follow_turn || $config?.enable_song || $config?.notify_user || $config?.notify_user_end_turn)}
                {#if signalView}<p class="signal" role="status"><span class={`signal-dot ${signalView.tone}`}></span>{signalView.text}</p>{/if}
                <button type="button" class="instruction-summary" on:click={showInstructions}>Ajouter l'option dans le lanceur</button>
              {/if}
              <div class="setting-row"><span><strong>Jouer un son</strong><small>Joue le fichier Oplata ou votre son personnalisé.</small></span><Switch ariaLabel="Jouer un son" checked={$config?.enable_song ?? false} on:change={() => handleToggle(toggleSound)} /></div>
              <div class="setting-row"><span><strong>Afficher une notification</strong><small>Affiche une notification quand un personnage doit jouer.</small></span><Switch ariaLabel="Afficher une notification" checked={$config?.notify_user ?? false} on:change={() => handleToggle(toggleNotify)} /></div>
              <div class="setting-row"><span><strong>Notifier la fin du tour</strong><small>Affiche une notification à la fin du tour.</small></span><Switch ariaLabel="Notifier la fin du tour" checked={$config?.notify_user_end_turn ?? false} on:change={() => handleToggle(toggleNotifyEnd)} /></div>
              <div class="setting-row"><span><strong>Afficher la liste des fenêtres</strong><small>Montre les personnages et leur tour dans une petite fenêtre.</small></span><Switch ariaLabel="Afficher la liste des fenêtres" checked={$auxVisible} on:change={(event) => handleAuxVisibility(event.detail)} /></div><p class="text-xs text-muted-foreground">Le son et les notifications utilisent le même signal.</p>
            </section>
            <section class="settings-card"><h2 class="section-title">Apparence</h2>
              <div><p class="mb-2 text-sm font-medium">Position de la notification</p><Select value={$config?.notification_position ?? "bottom_right"} options={positionOptions} placeholder="Choisir" on:change={onPositionSelect} /></div>
              <p class="mb-2 text-sm font-medium">Thème</p><Select value={$config?.theme ?? "dark"} options={themeOptions} placeholder="Choisir" on:change={onThemeSelect} />
              <p class="mb-2 mt-2 text-sm font-medium">Son personnalisé</p><div class="flex flex-wrap gap-2"><Button variant="secondary" on:click={handleSoundSelection}>Changer le son</Button></div>
              <p class="mb-2 mt-2 text-sm font-medium">Autre outil pour Wakfu</p><Button variant="ghost" on:click={() => openExternal("https://naquos.github.io/Gearfu")}>Ouvrir Gearfu, le trieur d'items</Button>
            </section>
          </div>
        </TabsContent>

        <TabsContent
          value="kikimeter"
          className="min-h-0 flex-1 overflow-y-auto border-none p-4 panel-cards"
        >
          {#if $kikimeter}
            <section
              class="settings-card space-y-4"
            >
              <div>
                <h2 class="section-title">Kikimeter en jeu</h2>
                <p class="text-xs text-muted-foreground">Le compteur reste local et affiche uniquement le combat en cours.</p>
                <p role="status" class="mt-2 text-sm font-medium" style:color={$kikimeter.log_healthy ? 'var(--ok)' : 'var(--warn)'}>{$kikimeter.log_healthy ? "Journal de combat lu" : "Journal de combat introuvable"}</p>
                <!-- svelte-ignore a11y-label-has-associated-control -->
                <!-- biome-ignore lint/a11y/noLabelWithoutControl: Switch renders the button control. -->
                <label class="setting-row"><span><strong>Afficher le Kikimeter en jeu</strong></span>
                  <Switch checked={$kikimeter.config.visible} ariaLabel="Afficher le Kikimeter en jeu" on:change={(event) => void handleKikimeterAction(() => setKikimeterVisible(event.detail))} /></label>
              </div>

              <div class="grid gap-4 md:grid-cols-2">
                <div class="space-y-2">
                  <p class="text-sm font-medium">Trier les personnages par</p>
                  <!-- biome-ignore lint/a11y/useSemanticElements: Named display and action groups are not form fieldsets. -->
                  <div role="group" class="flex flex-wrap gap-2" aria-label="Tri des personnages">
                    {#each KIKIMETER_METRICS as metric}
                      <button
                        type="button"
                        class={`inline-flex min-h-11 min-w-11 items-center gap-2 px-3 rounded-xl border transition hover:border-primary/70 hover:bg-panel-2 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary ${$kikimeter.config.selected_metric === metric.id ? "border-primary bg-primary/10" : "border-border/40 bg-panel-2"}`}
                        aria-label={`Trier par : ${metric.label}`}
                        aria-pressed={$kikimeter.config.selected_metric === metric.id}
                        title={metric.label}
                        on:click={() =>
                          void handleKikimeterAction(() => setKikimeterMetric(metric.id))}
                      >
                        <img class="h-6 w-6 object-contain" src={metric.icon} alt="" /><span>{metric.label}</span>
                      </button>
                    {/each}
                  </div>
                </div>
                <div class="space-y-2">
                  <p class="text-sm font-medium">Journal de combat</p>
                  {#each logLocationLines($kikimeter) as line}
                    <p class="break-all text-[11px] text-muted-foreground">{line}</p>
                  {/each}
                  <div class="flex gap-2">
                    <button
                      type="button"
                      class="inline-flex min-h-11 min-w-11 items-center gap-2 px-3 rounded-xl bg-secondary text-secondary-foreground transition hover:bg-secondary/80 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                      aria-label="Choisir le journal Wakfu"
                      title="Choisir le journal"
                      on:click={chooseKikimeterLog}
                    >
                      <UiIcon name="folder" /> Choisir le fichier
                    </button>
                    <button
                      type="button"
                      class="inline-flex min-h-11 min-w-11 items-center gap-2 px-3 rounded-xl border border-input text-muted-foreground transition hover:bg-panel-2 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                      aria-label="Détecter automatiquement le journal Wakfu"
                      title="Détection automatique"
                      on:click={detectKikimeterLog}
                    >
                      <UiIcon name="crosshair" /> Détecter automatiquement
                    </button>
                  </div>
                </div>
                <label class="space-y-2" for="kikimeter-opacity-settings">
                  <span class="flex items-center justify-between text-sm font-medium">
                    Opacité <output class="num">{Math.round(kikimeterOpacity)} %</output>
                  </span>
                  <input
                    id="kikimeter-opacity-settings"
                    class="range"
                    style={`--p: ${kikimeterOpacity}%`}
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
                    Taille <output class="num">{Math.round(kikimeterScale)} %</output>
                  </span>
                  <input
                    id="kikimeter-scale-settings"
                    class="range"
                    style={`--p: ${(kikimeterScale - 60) / 80 * 100}%`}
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
                <!-- svelte-ignore a11y-label-has-associated-control -->
                <!-- biome-ignore lint/a11y/noLabelWithoutControl: Switch renders the button control. -->
                <label class="setting-row"><span><strong>Toujours au premier plan</strong><small>Garde le Kikimeter en jeu devant Wakfu.</small></span><Switch checked={$kikimeter.config.always_on_top} ariaLabel="Toujours au premier plan" on:change={(event) => void handleKikimeterAction(() => setKikimeterAlwaysOnTop(event.detail))} /></label>
                <!-- svelte-ignore a11y-label-has-associated-control -->
                <!-- biome-ignore lint/a11y/noLabelWithoutControl: Switch renders the button control. -->
                <label class="setting-row"><span><strong>Clic au travers</strong><small>Laisse les clics atteindre le jeu.</small></span><Switch checked={$kikimeter.config.click_through} ariaLabel="Clic au travers" on:change={(event) => void handleKikimeterAction(() => setKikimeterClickThrough(event.detail))} /></label>
              </div>

              <div class="flex flex-wrap items-center gap-2 border-t border-border/30 pt-3">
                <button
                  type="button"
                  class="inline-flex min-h-11 min-w-11 items-center gap-2 px-3 rounded-xl bg-secondary text-secondary-foreground transition hover:bg-secondary/80 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                  aria-label={$kikimeter.snapshot.status === "paused" ? "Reprendre le Kikimeter" : "Mettre le Kikimeter en pause"}
                  title={$kikimeter.snapshot.status === "paused" ? "Reprendre" : "Pause"}
                  on:click={() =>
                    void handleKikimeterAction(() =>
                      setKikimeterPaused($kikimeter?.snapshot.status !== "paused"),
                    )}
                >
                  <UiIcon name={$kikimeter.snapshot.status === "paused" ? "play" : "pause"} /> {$kikimeter.snapshot.status === "paused" ? "Reprendre" : "Mettre en pause"}
                </button>
                <button
                  type="button"
                  class="inline-flex min-h-11 min-w-11 items-center gap-2 px-3 rounded-xl border border-input text-muted-foreground transition hover:bg-panel-2 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                  aria-label="Réinitialiser le combat en cours"
                  title="Réinitialiser le combat en cours"
                  on:click={() => void handleKikimeterAction(resetKikimeter)}
                >
                  <img class="h-5 w-5 object-contain" src={statisticsIcons.reset} alt="" /> Remettre le combat à zéro
                </button>
              </div>
            </section>


          {:else}
            <p class="text-sm text-muted-foreground">Chargement du Kikimeter…</p>
          {/if}
        </TabsContent>

        <TabsContent value="souffleur" className="min-h-0 flex-1 overflow-y-auto border-none p-4">
          {#if $config}
            <section class="settings-card">
              <h2 class="section-title">Souffleur</h2>
              <div class="setting-row"><span><strong>Activer le Souffleur</strong><small>Un petit rail sur le côté garde les dernières alertes de combat. Il apparaît quand Wakfu est au premier plan.</small></span><Switch ariaLabel="Activer le Souffleur" checked={$config.souffleur.enabled} disabled={souffleurSaving} on:change={(event) => void changeSouffleur({ enabled: event.detail })} /></div>
              <div class="setting-row"><span><strong>Voix</strong><small>Lit chaque alerte à voix haute.</small></span><Switch ariaLabel="Voix" checked={$config.souffleur.voice} disabled={souffleurSaving} on:change={(event) => void changeSouffleur({ voice: event.detail })} /></div>
              <div class="setting-row"><span><strong>Clic au travers</strong><small>Les clics vont au jeu. Désactive pour déplacer le rail.</small></span><Switch ariaLabel="Clic au travers" checked={$config.souffleur.click_through} disabled={souffleurSaving} on:change={(event) => void changeSouffleur({ click_through: event.detail })} /></div>
              <fieldset><legend class="text-sm font-semibold">Alertes</legend>
                <div class="grid md:grid-cols-2">
                  {#each ALERTS as alert}
                    <label class="flex min-h-11 cursor-pointer items-center gap-3 text-sm"><input type="checkbox" class="h-5 w-5 accent-primary" disabled={souffleurSaving} checked={$config.souffleur.alerts.includes(alert.kind)} on:change={(event) => toggleSouffleurAlert(alert.kind, event.currentTarget.checked)} />{alert.name} · {alert.state.toLocaleLowerCase('fr-FR')}</label>
                  {/each}
                </div>
              </fieldset>
              <label class="block text-sm font-semibold" for="hunted">Objets chassés</label>
              <textarea id="hunted" rows="2" class="w-full rounded-md border border-input bg-background p-2 text-sm" disabled={souffleurSaving} value={$config.souffleur.hunted.join('\n')} on:change={(event) => { const hunted = event.currentTarget.value.split('\n').map(name => name.trim()).filter(Boolean); if (hunted.length > 5) { toast({ title: 'Cinq objets maximum', variant: 'error' }); return; } event.currentTarget.value = hunted.join('\n'); void changeSouffleur({ hunted }); }}></textarea>
              <p class="text-xs text-muted-foreground">Un objet par ligne, cinq maximum.</p>
              <p class="truncate text-sm text-muted-foreground" title={$config.souffleur.characters.join(', ')}>{$config.souffleur.characters.length ? `Alertes de tes personnages : ${$config.souffleur.characters.join(', ')}.` : 'Aucun personnage vu pour l’instant : ouvre Wakfu.'}</p>
            </section>
          {/if}
        </TabsContent>

        <TabsContent
          value="statistiques"
          className="flex min-h-0 flex-1 flex-col overflow-y-auto border-none p-4"
        >
          {#if $kikimeter}
            {#if statisticsEncounters.length === 0 && !statisticsCharacters.some(character => character.fights > 0)}
              <section class="settings-card"><h2 class="section-title">Statistiques</h2><p>Aucun combat enregistré. Les statistiques se remplissent à la fin d'un combat.</p></section>
            {/if}
            {#if statisticsCharacters.length > 0 || statisticsEncounters.length > 0}
            <div class="flex flex-col gap-3 md:min-h-0 md:flex-1">
              <div class="flex flex-wrap items-center justify-between gap-3">
                <!-- biome-ignore lint/a11y/useSemanticElements: Named display and action groups are not form fieldsets. -->
                <div role="group" class="flex rounded-lg border border-border/40 bg-win p-1 text-xs" aria-label="Vue des statistiques">
                  <button
                    type="button"
                    value="characters"
                    class={`min-h-11 min-w-11 rounded-md px-3 py-1.5 transition ${statisticsView === "characters" ? "bg-panel-2 text-foreground" : "text-muted-foreground hover:text-foreground"}`}
                    aria-pressed={statisticsView === "characters"}
                    on:click={() => (statisticsView = "characters")}
                  >Personnages</button>
                  <button
                    type="button"
                    value="fights"
                    class={`min-h-11 min-w-11 rounded-md px-3 py-1.5 transition ${statisticsView === "fights" ? "bg-panel-2 text-foreground" : "text-muted-foreground hover:text-foreground"}`}
                    aria-pressed={statisticsView === "fights"}
                    on:click={() => (statisticsView = "fights")}
                  >Combats</button>
                </div>
                {#if statisticsCharacters.some(character => character.fights > 0)}
                <div class="flex flex-wrap gap-2">
                  <div class="rounded-lg border border-border/40 bg-win px-3 py-1"><span class="block text-[11px] text-muted-foreground">Combats archivés</span><strong class="figure num text-lg" use:countTo={{ value: statisticsEncounters.length, format: formatCount }}></strong></div>
                  {#each historyFigures as metric}
                    <div class="rounded-lg border border-border/40 bg-win px-3 py-1"><span class="block text-[11px] text-muted-foreground">{metric.label}</span><strong class="figure num text-lg" use:countTo={{ value: statisticsCharacters.reduce((sum, character) => sum + character[metric.field], 0), format: formatCount }}></strong></div>
                  {/each}
                </div>
                {/if}
                {#if statisticsView === "fights"}
                  <button
                    type="button"
                    class="min-h-11 min-w-11 flex items-center gap-2 rounded-lg border border-red-400/30 px-3 py-1.5 text-xs text-red-200 transition hover:bg-red-500/10 disabled:cursor-default disabled:opacity-40"
                    aria-label="Effacer les 50 derniers combats"
                    disabled={statisticsEncounters.length === 0}
                    on:click={() => void handleClearKikimeterFightHistory()}
                  >
                    <UiIcon name="trash" className="h-3.5 w-3.5" />
                    Effacer l’historique
                  </button>
                {/if}
              </div>

              {#if statisticsView === "characters"}
            <div class="grid gap-4 md:min-h-0 md:flex-1 md:grid-cols-[19rem_minmax(0,1fr)]">
              <aside class="flex min-h-0 flex-col rounded-2xl border border-border/40 bg-win p-3">
                <div class="mb-2 flex items-center justify-between gap-3">
                  <h2 class="text-base font-semibold">Personnages</h2>
                  <span class="rounded-full border border-border/40 bg-panel-2 px-2 py-1 text-[10px] text-muted-foreground">
                    {statisticsCharacters.length}
                  </span>
                </div>

                <input
                  class="w-full rounded-lg border border-border/40 bg-win px-3 py-2 text-xs text-foreground outline-none transition placeholder:text-muted-foreground focus:border-primary/70 focus:ring-1 focus:ring-primary/50"
                  type="search"
                  placeholder="Rechercher un personnage"
                  bind:value={statisticsQuery}
                />

                <div class="mt-3 flex items-center justify-between text-[11px] text-muted-foreground">
                  <span>{selectedStatisticsCharacters.length} sélectionnés · max. 6</span>
                  <button
                    type="button"
                    class="min-h-11 min-w-11 rounded-md px-3 py-1 text-foreground transition hover:bg-panel-2 disabled:opacity-40"
                    disabled={selectedStatisticsCharacters.length === 0}
                    on:click={() => (selectedStatisticsCharacters = [])}
                  >Effacer</button>
                </div>

                <div class="mt-2 min-h-0 flex-1 space-y-1 overflow-y-auto pr-1" data-compact-targets>
                  {#each filteredStatisticsCharacters as character (character.name)}
                    {@const breed = character.class_override ?? character.detected_breed}
                    {@const selected = selectedStatisticsCharacters.includes(character.name)}
                    <article class={`group flex items-center rounded-xl border transition ${selected ? "border-primary/45 bg-primary/10" : "border-transparent hover:border-border/40 hover:bg-panel-2"}`}>
                      <button
                        type="button"
                        class="min-h-11 min-w-0 flex flex-1 items-center gap-1 rounded-lg p-1 text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                        aria-pressed={selected}
                        aria-label={`${selected ? "Retirer" : "Comparer"} ${character.name}`}
                        disabled={selectedStatisticsCharacters.length >= 6 && !selected}
                        title={selectedStatisticsCharacters.length >= 6 && !selected ? "Six personnages sont déjà sélectionnés" : `${character.name} · ${KIKIMETER_CLASSES.find((entry) => entry.id === breed)?.label ?? "Classe inconnue"}`}
                        on:click={() => toggleStatisticsCharacter(character.name)}
                      >
                        <span class={`grid h-5 w-5 shrink-0 place-items-center rounded-md border text-[11px] ${selected ? "border-primary bg-primary text-primary-foreground" : "border-border/50 text-transparent"}`} aria-hidden="true">✓</span>
                        <span class="grid h-7 w-7 shrink-0 place-items-center overflow-hidden rounded-lg border border-border/40 bg-panel-2">
                          {#if classAsset(breed)}
                            <KikiHead {breed} sex={character.sex} hair={character.hair_color} skin={character.skin_color} size={28} />
                          {:else}
                            <span class="text-xs font-semibold">{character.name.slice(0, 1)}</span>
                          {/if}
                        </span>
                        <span class="min-w-0 flex-1">
                          <span class="block truncate text-xs font-semibold" title={character.name}>{character.name}</span>
                          <span class="flex items-center gap-1 text-[10px] tabular-nums text-muted-foreground">
                            <span role="img" class="inline-flex items-center gap-0.5" aria-label={`${character.fights} combat${character.fights === 1 ? "" : "s"}`} title="Combats complets">
                              <img class="h-3 w-3 object-contain" src={statisticsIcons.fights} alt="" />
                              {numberFormatter.format(character.fights)}
                            </span>
                            <span role="img" class="inline-flex items-center gap-0.5" aria-label={`${character.eliminations} élimination${character.eliminations === 1 ? "" : "s"}`} title="Éliminations attribuées">
                              <img class="h-3 w-3 object-contain" src={statisticsIcons.eliminations} alt="" />
                              {numberFormatter.format(character.eliminations)}
                            </span>
                            <span role="img" class="inline-flex items-center gap-0.5" aria-label={`${character.suffered_kos} KO subi${character.suffered_kos === 1 ? "" : "s"}`} title="KO subis">
                              <img class="h-3 w-3 object-contain" src={statisticsIcons.sufferedKo} alt="" />
                              {numberFormatter.format(character.suffered_kos)}
                            </span>
                          </span>
                        </span>
                      </button>

                      <div class="flex shrink-0 items-center">
                        <button
                          type="button"
                          class="grid h-7 w-7 place-items-center rounded-md text-muted-foreground transition hover:bg-panel-2 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                          aria-label={`Choisir l’apparence de ${character.name}`}
                          title="Choisir l’apparence"
                          on:click={(event) => void openClassPicker(character.name, event)}
                        ><UiIcon name="spark" className="h-3.5 w-3.5" /></button>
                        <button
                          type="button"
                          class="grid h-7 w-7 place-items-center rounded-md text-muted-foreground transition hover:bg-panel-2 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                          aria-label={`Réinitialiser les statistiques de ${character.name}`}
                          title="Réinitialiser les statistiques"
                          on:click={() => void handleResetKikimeterCharacter(character.name)}
                        ><img class="h-4 w-4 object-contain" src={statisticsIcons.reset} alt="" /></button>
                        <button
                          type="button"
                          class="grid h-7 w-7 place-items-center rounded-md text-red-300 transition hover:bg-red-500/10 hover:text-red-200 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-red-300"
                          aria-label={`Supprimer ${character.name}`}
                          title="Supprimer la fiche et les totaux du personnage"
                          on:click={() => void handleDeleteKikimeterCharacter(character.name)}
                        ><UiIcon name="trash" className="h-3.5 w-3.5" /></button>
                      </div>
                    </article>
                  {:else}
                    <p class="rounded-xl border border-dashed border-border/40 px-3 py-6 text-center text-xs text-muted-foreground">
                      Aucun personnage ne correspond à cette recherche.
                    </p>
                  {/each}
                </div>
              </aside>

              <section class="flex min-h-0 flex-col overflow-hidden rounded-2xl border border-border/40 bg-win p-4">
                <div class="flex flex-wrap items-start justify-between gap-3">
                  <div>
                    <p class="text-[10px] font-semibold uppercase tracking-[0.18em] text-primary">Comparaison</p>
                    <h2 class="mt-1 text-lg font-semibold">Comparer les personnages</h2>
                    <details class="text-xs text-muted-foreground"><summary class="flex min-h-11 cursor-pointer items-center">Comment c'est calculé</summary><p>Totaux des combats complets observés localement. Les combats partiels restent consultables dans la vue Combats mais sont exclus de ces totaux. « Par combat » divise chaque total par le nombre de combats complets du personnage.</p></details>
                  </div>
                  <div class="flex rounded-lg border border-border/40 bg-win p-1 text-xs">
                    <button
                      type="button"
                      class={`min-h-11 min-w-11 rounded-md px-3 py-1.5 transition ${!statisticsPerFight ? "bg-panel-2 text-foreground" : "text-muted-foreground hover:text-foreground"}`}
                      aria-pressed={!statisticsPerFight}
                      on:click={() => (statisticsPerFight = false)}
                    >Totaux</button>
                    <button
                      type="button"
                      class={`min-h-11 min-w-11 rounded-md px-3 py-1.5 transition ${statisticsPerFight ? "bg-panel-2 text-foreground" : "text-muted-foreground hover:text-foreground"}`}
                      aria-pressed={statisticsPerFight}
                      on:click={() => (statisticsPerFight = true)}
                    >Par combat</button>
                  </div>
                </div>

                <!-- biome-ignore lint/a11y/useSemanticElements: Named display and action groups are not form fieldsets. -->
                <div role="group" class="mt-3 flex flex-wrap gap-1.5" aria-label="Métriques comparées">
                  {#each KIKIMETER_COMPARISON_METRICS as metric}
                    <button
                      type="button"
                      class={`min-h-11 min-w-11 flex items-center gap-2 rounded-lg border px-3 py-2 text-xs transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary ${selectedStatisticsMetrics.includes(metric.id) ? "border-line bg-panel-2 text-foreground" : "border-border/40 bg-win text-muted-foreground opacity-55 hover:bg-panel-2 hover:text-foreground hover:opacity-100"}`}
                      aria-label={`${selectedStatisticsMetrics.includes(metric.id) ? "Masquer" : "Afficher"} : ${metric.label}`}
                      aria-pressed={selectedStatisticsMetrics.includes(metric.id)}
                      on:click={() => toggleStatisticsMetric(metric.id)}
                    >
                      <img class="h-5 w-5 object-contain" src={metric.icon} alt="" />
                      <span class="h-2 w-2 rounded-full" style={`background-color: ${metric.color}`}></span>
                      <span>{metric.label}</span>
                    </button>
                  {/each}
                </div>

                {#if $kikimeter.history_error}
                  <p class="mt-4 rounded-lg border border-red-400/50 bg-red-500/10 p-3 text-xs text-red-100">
                    {$kikimeter.history_error}
                  </p>
                {/if}

                <div class="mt-3 min-h-0 flex-1 overflow-y-auto rounded-xl border border-border/30 bg-win p-4" data-stats-chart>
                  {#if comparedStatisticsCharacters.length}
                    <div class="mb-3 grid grid-cols-[7.5rem_minmax(0,1fr)_4.75rem] items-end gap-2 text-[9px] tabular-nums text-muted-foreground">
                      <span>Métriques actives</span>
                      <div class="flex justify-between border-b border-border/35 pb-1">
                        <span>0</span>
                        <span>{numberFormatter.format(statisticsMaximum)}</span>
                      </div>
                      <span class="text-right">Valeur</span>
                    </div>
                    <div class="space-y-6">
                      {#each comparedStatisticsCharacters as character (character.name)}
                        {@const breed = character.class_override ?? character.detected_breed}
                        <div>
                          <div class="mb-2 flex items-center gap-2 text-xs">
                            <div class="flex min-w-0 items-center gap-2">
                              {#if classAsset(breed)}
                                <KikiHead {breed} sex={character.sex} hair={character.hair_color} skin={character.skin_color} size={28} />
                              {:else}
                                <span class="grid h-7 w-7 shrink-0 place-items-center rounded-full bg-panel-2 font-semibold">{character.name.slice(0, 1)}</span>
                              {/if}
                              <span class="truncate font-semibold">{character.name}</span>
                              <span class="ml-auto flex shrink-0 items-center gap-2 text-[10px] tabular-nums text-muted-foreground">
                                <span role="img" class="inline-flex items-center gap-0.5" aria-label={`${character.fights} combat${character.fights === 1 ? "" : "s"}`} title="Combats complets">
                                  <img class="h-[18px] w-[18px] object-contain" src={statisticsIcons.fights} alt="" />
                                  {numberFormatter.format(character.fights)}
                                </span>
                                <span role="img" class="inline-flex items-center gap-0.5" aria-label={`${character.eliminations} élimination${character.eliminations === 1 ? "" : "s"}`} title="Éliminations attribuées">
                                  <img class="h-[18px] w-[18px] object-contain" src={statisticsIcons.eliminations} alt="" />
                                  {numberFormatter.format(character.eliminations)}
                                </span>
                                <span role="img" class="inline-flex items-center gap-0.5" aria-label={`${character.suffered_kos} KO subi${character.suffered_kos === 1 ? "" : "s"}`} title="KO subis">
                                  <img class="h-[18px] w-[18px] object-contain" src={statisticsIcons.sufferedKo} alt="" />
                                  {numberFormatter.format(character.suffered_kos)}
                                </span>
                              </span>
                            </div>
                          </div>
                          <div class="space-y-1.5">
                            {#each visibleStatisticsMetrics as metric}
                              {@const value = historyMetricValue(character, metric.id, statisticsPerFight)}
                              {@const width = value > 0 && statisticsMaximum > 0 ? Math.max(2, Math.round((value / statisticsMaximum) * 100)) : 0}
                              <div class="grid grid-cols-[7.5rem_minmax(0,1fr)_4.75rem] items-center gap-2">
                                <div class="flex min-w-0 items-center gap-1.5 text-[10px] text-muted-foreground">
                                  <img class="h-4 w-4 shrink-0 object-contain" src={metric.icon} alt="" />
                                  <span class="truncate">{metric.label}</span>
                                </div>
                                <div class="h-4 overflow-hidden rounded border border-border/25 bg-panel-2">
                                  <div
                                    class="history-bar h-full rounded-sm transition-[width] duration-200"
                                    style={`width: ${width}%; --bar-color: var(--${historyColour(metric.id)})`}
                                  ></div>
                                </div>
                                <strong class="text-right text-[11px] num">{character.fights ? numberFormatter.format(value) : 'non mesuré'}</strong>
                              </div>
                            {/each}
                          </div>
                        </div>
                      {/each}
                    </div>
                  {:else}
                    <div class="grid h-full min-h-40 place-items-center text-center text-xs text-muted-foreground">
                      <div>
                        <UiIcon name="activity" className="mx-auto mb-2 h-6 w-6" />
                        <p>Sélectionnez des personnages dans la bibliothèque.</p>
                      </div>
                    </div>
                  {/if}
                </div>

                {#if comparedStatisticsCharacters.some(character => character.fights > 0)}
                <dl class="mt-3 grid shrink-0 grid-cols-4 gap-2" data-stats-totals>
                  <div class="rounded-xl border border-border/30 bg-panel-2 px-3 py-2">
                    <dt class="flex items-center gap-1 text-[10px] uppercase tracking-wide text-muted-foreground">
                      <img class="h-4 w-4 object-contain" src={statisticsIcons.fights} alt="" />
                      Combats
                    </dt>
                    <dd class="mt-1 text-base font-semibold tabular-nums">{numberFormatter.format(selectedStatisticsFights)}</dd>
                  </div>
                  <div class="rounded-xl border border-border/30 bg-panel-2 px-3 py-2">
                    <dt class="flex items-center gap-1 text-[10px] uppercase tracking-wide text-muted-foreground">
                      <img class="h-4 w-4 object-contain" src={statisticsIcons.eliminations} alt="" />
                      Éliminations
                    </dt>
                    <dd class="mt-1 text-base font-semibold tabular-nums">{numberFormatter.format(selectedStatisticsEliminations)}</dd>
                  </div>
                  <div class="rounded-xl border border-border/30 bg-panel-2 px-3 py-2">
                    <dt class="text-[10px] uppercase tracking-wide text-muted-foreground">Dégâts cumulés</dt>
                    <dd class="mt-1 text-base font-semibold tabular-nums">{numberFormatter.format(selectedStatisticsDamage)}</dd>
                  </div>
                  <div class="rounded-xl border border-border/30 bg-panel-2 px-3 py-2">
                    <dt class="flex items-center gap-1 text-[10px] uppercase tracking-wide text-muted-foreground">
                      <img class="h-4 w-4 object-contain" src={statisticsIcons.sufferedKo} alt="" />
                      KO subis
                    </dt>
                    <dd class="mt-1 text-base font-semibold tabular-nums">{numberFormatter.format(selectedStatisticsKos)}</dd>
                  </div>
                </dl>
                {/if}
              </section>
            </div>
              {:else}
                <div class="grid gap-4 md:min-h-0 md:flex-1 md:grid-cols-[19rem_minmax(0,1fr)]">
                  <aside class="flex min-h-0 flex-col rounded-2xl border border-border/40 bg-win p-3">
                    <div class="mb-3 flex items-start justify-between gap-3">
                      <div>
                        <p class="text-[10px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">Historique local</p>
                        <h2 class="mt-1 text-base font-semibold">Combats</h2>
                      </div>
                      <span class="rounded-full border border-border/40 bg-panel-2 px-2 py-1 text-[10px] text-muted-foreground">
                        {statisticsEncounters.length}/50
                      </span>
                    </div>

                    <div class="min-h-0 flex-1 space-y-1 overflow-y-auto pr-1">
                      {#each statisticsEncounters as encounter (encounter.id)}
                        <button
                          type="button"
                          class={`min-h-11 min-w-11 px-3 flex w-full items-center gap-3 rounded-xl border p-2 text-left transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary ${selectedStatisticsEncounter?.id === encounter.id ? "border-primary/45 bg-primary/10" : "border-transparent hover:border-border/40 hover:bg-panel-2"}`}
                          aria-pressed={selectedStatisticsEncounter?.id === encounter.id}
                          on:click={() => writeRoute({ tab: 'statistiques', combat: encounter.id })}
                        >
                          <span class="grid h-9 w-9 shrink-0 place-items-center rounded-lg border border-border/35 bg-panel-2">
                            <img class="h-7 w-7 object-contain" src={statisticsIcons.fights} alt="" />
                          </span>
                          <span class="min-w-0 flex-1">
                            <span class="block truncate text-xs font-semibold">{encounterDate(encounter)}</span>
                            <span class="mt-0.5 flex items-center gap-2 text-[10px] text-muted-foreground">
                              <span class={encounter.partial ? "text-amber-300" : "text-emerald-300"}>{encounter.partial ? "Partiel" : "Complet"}</span>
                              <span>{encounter.players.length} participant{encounter.players.length === 1 ? "" : "s"}</span>
                            </span>
                          </span>
                        </button>
                      {:else}
                        <div class="grid min-h-40 place-items-center rounded-xl border border-dashed border-border/40 px-4 text-center text-xs text-muted-foreground">
                          <div>
                            <img class="mx-auto mb-2 h-8 w-8 object-contain opacity-60" src={statisticsIcons.fights} alt="" />
                            <p>Aucun combat archivé.</p>
                            <p class="mt-1 text-[10px]">Les prochains combats terminés apparaîtront ici.</p>
                          </div>
                        </div>
                      {/each}
                    </div>
                  </aside>

                  <section class="flex min-h-0 flex-col overflow-hidden rounded-2xl border border-border/40 bg-win p-4">
                    {#if selectedStatisticsEncounter}
                      <div><Button variant="ghost" on:click={() => writeRoute({ tab: 'statistiques' })}>Retour aux combats</Button></div>
                      <div class="flex flex-wrap items-start justify-between gap-3">
                        <div>
                          <p class="text-[10px] font-semibold uppercase tracking-[0.18em] text-primary">Détail du combat</p>
                          <h2 class="mt-1 text-lg font-semibold">{encounterDate(selectedStatisticsEncounter)}</h2>
                          <p class="mt-1 text-xs text-muted-foreground">
                            {selectedStatisticsEncounter.players.length} participant{selectedStatisticsEncounter.players.length === 1 ? "" : "s"} · classement selon le tri du Kikimeter
                          </p>
                        </div>
                        <span class={`rounded-full border px-2.5 py-1 text-[10px] font-semibold ${selectedStatisticsEncounter.partial ? "border-amber-300/35 bg-amber-400/10 text-amber-200" : "border-emerald-300/35 bg-emerald-400/10 text-emerald-200"}`}>
                          {selectedStatisticsEncounter.partial ? "Combat partiel" : "Combat complet"}
                        </span>
                      </div>

                      <div class="mt-4 min-h-0 flex-1 space-y-3 overflow-y-auto pr-1">
                        {#each selectedStatisticsEncounterPlayers as player (player.name)}
                          {@const character = fightCharacter(player)}
                          {@const breed = character?.class_override ?? player.breed}
                          <article class="rounded-xl border border-border/30 bg-win p-3">
                            <div class="mb-3 flex min-w-0 items-center gap-2">
                              {#if classAsset(breed)}
                                <KikiHead {breed} sex={character?.sex} hair={character?.hair_color} skin={character?.skin_color} size={36} />
                              {:else}
                                <span class="grid h-9 w-9 shrink-0 place-items-center rounded-full bg-panel-2 text-sm font-semibold">{player.name.slice(0, 1)}</span>
                              {/if}
                              <span class="min-w-0 flex-1 truncate text-sm font-semibold">{player.name}</span>
                              <span class="flex shrink-0 items-center gap-2 text-[10px] tabular-nums text-muted-foreground">
                                <span class="inline-flex items-center gap-0.5" title="Éliminations attribuées">
                                  <img class="h-[18px] w-[18px] object-contain" src={statisticsIcons.eliminations} alt="" />
                                  {numberFormatter.format(player.eliminations)}
                                </span>
                                <span class="inline-flex items-center gap-0.5" title="KO subis">
                                  <img class="h-[18px] w-[18px] object-contain" src={statisticsIcons.sufferedKo} alt="" />
                                  {numberFormatter.format(player.suffered_kos)}
                                </span>
                              </span>
                            </div>

                            <div class="grid grid-cols-2 gap-2">
                              {#each KIKIMETER_METRICS as metric}
                                {@const value = metricValue(player, metric.id)}
                                {@const width = percentOfMax(value, statisticsEncounterMaximums[metric.id])}
                                <div class="relative min-w-0 overflow-hidden rounded-lg border border-border/25 bg-panel-2 px-2.5 py-2">
                                  <div class="absolute inset-y-0 left-0 opacity-20" style={`width: ${width}%; background-color: ${metric.color}`}></div>
                                  <div class="relative flex items-center gap-2">
                                    <img class="h-5 w-5 shrink-0 object-contain" src={metric.icon} alt="" />
                                    <span class="min-w-0 flex-1 truncate text-[10px] text-muted-foreground">{metric.label}</span>
                                    <strong class="text-xs tabular-nums">{numberFormatter.format(value)}</strong>
                                  </div>
                                </div>
                              {/each}
                            </div>
                          </article>
                        {/each}
                      </div>

                      <p class="mt-3 text-[10px] text-muted-foreground">
                        Les quatre métriques utilisent chacune leur propre maximum pour ce combat. Les combats partiels restent consultables mais ne modifient pas les totaux des personnages.
                      </p>
                    {:else}
                      <div class="grid h-full min-h-40 place-items-center text-center text-xs text-muted-foreground">
                        <div>
                          <UiIcon name="activity" className="mx-auto mb-2 h-6 w-6" />
                          <p>Terminez un combat pour afficher son détail.</p>
                        </div>
                      </div>
                    {/if}
                  </section>
                </div>
              {/if}
            </div>
            {/if}

            {#if classPickerCharacter}
              <div
                class="fixed inset-0 z-50 grid place-items-center bg-win p-6 backdrop-blur-sm"
                role="presentation"
                on:click={handleClassPickerBackdrop}
              >
                <div
                  class="w-full max-w-xl max-h-[90vh] overflow-y-auto rounded-2xl border border-border/60 bg-background p-4 shadow-2xl"
                  role="dialog"
                  aria-modal="true"
                  aria-labelledby="class-picker-title"
                >
                  <div class="mb-4 flex items-center justify-between gap-3">
                    <div>
                      <h3 id="class-picker-title" class="text-base font-semibold">Apparence de {classPickerCharacter}</h3>
                      <p class="text-xs text-muted-foreground">Classe, sexe et couleurs du personnage.</p>
                    </div>
                    <button
                      bind:this={classPickerDialog}
                      type="button"
                      class="min-h-11 min-w-11 px-3 grid h-9 w-9 place-items-center rounded-lg text-lg text-muted-foreground hover:bg-panel-2 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                      aria-label="Fermer le sélecteur de classe"
                      title="Fermer"
                      on:click={closeClassPicker}
                    >×</button>
                  </div>
                  <div class="grid grid-cols-5 gap-2 sm:grid-cols-7">
                    <button
                      type="button"
                      class={`min-h-11 min-w-11 px-3 grid aspect-square place-items-center rounded-xl border border-dashed text-muted-foreground transition hover:border-primary/70 hover:bg-panel-2 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary ${selectedClassBreed === null ? "border-primary bg-primary/10" : "border-border/60 bg-panel-2"}`}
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
                        class={`min-h-11 min-w-11 px-3 grid aspect-square place-items-center overflow-hidden rounded-xl border transition hover:border-primary/70 hover:bg-panel-2 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary ${characterClass.id === selectedClassBreed ? "border-primary bg-primary/10" : "border-border/40 bg-panel-2"}`}
                        aria-label={`Choisir la classe ${characterClass.label}`}
                        aria-pressed={characterClass.id === selectedClassBreed}
                        title={characterClass.label}
                        on:click={() => chooseKikimeterClass(characterClass.id)}
                      >
                        <img class="h-full w-full object-contain" src={classAsset(characterClass.id) ?? ""} alt="" />
                      </button>
                    {/each}
                  </div>
                  {#if pickerAppearance}
                    <div class="mt-4 flex items-center gap-4">
                      <KikiHead breed={pickerBreed} sex={appearanceDraft.sex} hair={appearanceDraft.hair_color} skin={appearanceDraft.skin_color} size={72} />
                      <div class="space-y-2">
                        <p class="text-sm font-medium">Sexe</p>
                        <div class="flex flex-wrap gap-2">
                          {#each [{ value: null, label: "Auto" }, { value: "male", label: "♂ Masculin" }, { value: "female", label: "♀ Féminin" }] as option}
                            <button type="button" class="min-h-11 min-w-11 rounded-lg border border-border/50 px-3 py-1 text-xs aria-pressed:bg-primary/30" aria-pressed={appearanceDraft.sex === option.value} on:click={() => updateAppearance("sex", option.value)}>{option.label}</button>
                          {/each}
                        </div>
                      </div>
                    </div>
                    <div class="mt-4 space-y-3">
                      {#each colourRows as colour}
                        {#if colour.field !== "hair_color" || (pickerBreed && HEAD_MANIFEST[pickerBreed].hair !== null)}
                          <div class="flex items-center gap-3 text-sm">
                            <label class="flex items-center gap-3">{colour.label}<input type="color" value={colour.value ?? "#ffffff"} on:input={(event) => updateAppearance(colour.field, inputValue(event), false)} on:change={() => saveAppearance()} /></label>
                            {#if appearanceDraft[colour.field]}
                              <button type="button" class="min-h-11 min-w-11 px-3 text-xs underline" on:click={() => updateAppearance(colour.field, null)}>Couleur de la classe</button>
                            {/if}
                          </div>
                        {/if}
                      {/each}
                    </div>
                  {/if}
                </div>
              </div>
            {/if}
          {:else}
            <p class="text-sm text-muted-foreground">Chargement des statistiques…</p>
          {/if}
        </TabsContent>

{#if method === "ocr"}
        <TabsContent
          value="ocr"
          className="min-h-0 flex-1 overflow-y-auto border-none p-4 panel-cards"
        >
          <section
            class="settings-card space-y-3"
          >
            <div class="flex items-center justify-between gap-3">
              <div>
                <h2 class="section-title">Profils</h2>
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
                    class="w-full rounded-lg border border-border/40 bg-win px-3 py-2 text-sm text-foreground"
                    placeholder="Nom du profil"
                    bind:value={profileName}
                  />
                  <Button size="sm" on:click={() => handleSaveProfile(profileName)}>
                    Enregistrer
                  </Button>
                </div>
                <p class="text-[11px] text-muted-foreground">
                  Enregistre ou remplace le profil indiqué avec les réglages actuels.
                </p>
              </div>

              <div class="space-y-2">
                <label class="text-sm font-medium" for="profile-list">Profils disponibles</label>
                <p class="text-[11px] leading-4 text-muted-foreground">« Charger » remplace vos réglages de détection par ceux du profil. Un profil par écran ou par ordinateur évite de tout refaire.</p>
                <div
                  id="profile-list"
                  class="space-y-2 rounded-lg border border-border/40 bg-win p-2 text-sm"
                >
                  {#if visibleProfiles.length > 0}
                    {#each visibleProfiles as profile (profile.name)}
                      <div
                        class="flex items-center justify-between rounded-md px-2 py-1 hover:bg-panel-2"
                      >
                        <div class="text-xs">
                          <p class="font-semibold">{profile.name}</p>
                          {#if profile.detection?.match_threshold != null}<p class="text-[11px] text-muted-foreground">Tolérance : <span class="num">{profile.detection.match_threshold.toFixed(2)}</span></p>{/if}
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
                            Supprimer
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
            class="settings-card space-y-3"
          >
            <h2 class="section-title">Détection</h2>
            <!-- svelte-ignore a11y-label-has-associated-control -->
            <!-- biome-ignore lint/a11y/noLabelWithoutControl: Switch renders the button control. -->
            <label class="setting-row"><span><strong>Détecter le bouton Passer</strong><small>Repère votre tour quand le bouton Passer apparaît en jeu. Si la lecture du nom est aussi désactivée, WakFocus ne détecte plus votre tour.</small></span><Switch checked={passDetectionEnabled} ariaLabel="Détecter le bouton Passer" on:change={(event) => handlePassDetectionToggle(event.detail)} /></label>
            <!-- svelte-ignore a11y-label-has-associated-control -->
            <!-- biome-ignore lint/a11y/noLabelWithoutControl: Switch renders the button control. -->
            <label class="setting-row"><span><strong>Lire le nom du personnage</strong><small>Lit le nom affiché en combat pour dire quel personnage doit jouer. Désactivé, les alertes n'indiquent plus de nom.</small></span><Switch checked={ocrEnabled} ariaLabel="Lire le nom du personnage" on:change={(event) => handleOcrToggle(event.detail)} /></label>
            <div class="grid gap-3 md:grid-cols-3">
              <div class="space-y-1">
                <label class="text-xs font-medium" for="scan-interval">Intervalle de détection (ms)</label>
                <input id="scan-interval"
                  type="number"
                  min="200"
                  max="2000"
                  step="50"
                  class="w-full rounded-lg border border-border/40 bg-win px-3 py-2 text-xs text-foreground"
                  value={scanInterval}
                  on:change={(event) => handleScanIntervalChange(inputValue(event))}
                />
                <p class="text-[11px] leading-4 text-muted-foreground">Temps entre deux regards sur l'écran. Plus bas, l'alerte arrive plus vite mais le processeur travaille plus. Minimum 200 ms.</p>
              </div>
              <div class="space-y-1">
                <label class="text-xs font-medium" for="name-interval">Fréquence de lecture du nom (ms)</label>
                <input id="name-interval"
                  type="number"
                  min="50"
                  max="2000"
                  step="10"
                  class="w-full rounded-lg border border-border/40 bg-win px-3 py-2 text-xs text-foreground"
                  value={ocrSampleInterval}
                  on:input={(event) =>
                    handleOcrSampleIntervalChange(inputValue(event))
                  }
                />
                <p class="text-[11px] leading-4 text-muted-foreground">Temps entre deux lectures du nom. Plus bas, le nom est reconnu plus vite, au prix de plus de calcul. Par défaut 100 ms.</p>
              </div>
              <div class="space-y-1">
                <label class="text-xs font-medium" for="name-confirmations">Confirmations nécessaires</label>
                <input id="name-confirmations"
                  type="number"
                  min="1"
                  max="10"
                  step="1"
                  class="w-full rounded-lg border border-border/40 bg-win px-3 py-2 text-xs text-foreground"
                  value={ocrConfirmations}
                  on:input={(event) =>
                    handleOcrConfirmationsChange(inputValue(event))
                  }
                />
                <p class="text-[11px] leading-4 text-muted-foreground">Lectures identiques avant d'adopter un nouveau nom. Plus haut, moins d'erreurs de lecture mais un changement plus lent. Par défaut 5.</p>
              </div>
            </div>
          </section>

          <section
            class="settings-card space-y-3"
          >
            <div class="flex items-center justify-between gap-3">
              <div>
                <h2 class="section-title">Tolérance</h2>
                <p class="text-xs text-muted-foreground">Écart accepté entre l'écran et l'image enregistrée du bouton Passer, de 0 (identique) à 1 (très tolérant). Si WakFocus rate votre tour, montez-la un peu ; s'il vous prévient à tort, baissez-la.</p>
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
                class="range md:w-2/3"
                aria-label="Tolérance de détection"
                style={`--p: ${matchThreshold * 100}%`}
              />
              <div class="flex items-center gap-2">
                <label class="text-xs" for="tolerance-value">Tolérance</label><input id="tolerance-value"
                  type="number"
                  min="0"
                  max="1"
                  step="0.01"
                  class="w-24 rounded-lg border border-border/40 bg-win px-3 py-2 text-sm text-foreground"
                  value={matchThresholdDisplay}
                  on:input={(event) => handleMatchThresholdChange(inputValue(event))}
                />
                <span class="text-xs text-muted-foreground">Actif</span>
              </div>
            </div>
          </section>

          <section
            class="settings-card space-y-3"
          >
            <div class="flex items-center justify-between gap-3">
              <div>
                <h2 class="section-title">Taille du modèle du bouton Passer</h2>
                <p class="text-xs text-muted-foreground">Taille de l'image du bouton Passer gardée pour la comparaison. Petite, elle tolère mieux les petits changements d'affichage ; grande, elle est plus précise. Changer la taille recapture le bouton à l'écran : faites-le pendant votre tour, bouton Passer visible.</p>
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
                <label class="text-xs" for="template-size">Taille du modèle (px)</label><input id="template-size"
                  type="number"
                  min="12"
                  max="256"
                  step="1"
                  class="w-24 rounded-lg border border-border/40 bg-win px-3 py-2 text-sm text-foreground"
                  bind:value={templateSize}
                  on:input={() => handleTemplateSizeChange(templateSize)}
                />
                <span class="text-xs text-muted-foreground">Actif</span>
              </div>
            </div>
          </section>

          <section
            class="settings-card space-y-3"
          >
            <div class="flex items-center justify-between gap-3">
              <div>
                <h2 class="section-title">Zones à calibrer</h2>
                <p class="text-xs text-muted-foreground">
                  Ajustez le bouton Passer, le nom actif, l’initiative et les PA/PM. Chaque zone est enregistrée dans le profil actif.
                </p>
              </div>
              <Button size="sm" on:click={openCalibrator}>Calibrer</Button>
            </div>
            <div
              class="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-border/40 bg-win px-3 py-3"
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
                  Initiative : {passRegionText($config?.detection?.timeline_region ?? null)}
                </p>
                <p class="text-xs text-muted-foreground">
                  PA/PM: {passRegionText($config?.detection?.pa_pm_region ?? null)}
                </p>
              </div>
              <div class="flex gap-2">
                <Button size="sm" variant="secondary" on:click={copyPassRegion}
                  >Copier la zone Passer</Button
                >
                <Button
                  size="sm"
                  variant="ghost"
                  on:click={resetPassRegion}
                  disabled={!$config?.detection?.pass_region}
                >
                  Réinitialiser la zone Passer
                </Button>
              </div>
            </div>
          </section>
        </TabsContent>

{/if}
        <TabsContent
          value="diagnostic"
          className="min-h-0 flex-1 overflow-y-auto border-none p-4 panel-cards"
        >
          <section class="settings-card">
            <h2 class="section-title">Autorisations</h2>
            <p class="mb-3 text-xs text-muted-foreground">Accessibilité : pour lire le nom des fenêtres et changer de fenêtre. {#if method === 'ocr'}Enregistrement de l'écran : pour l'OCR.{/if}</p>
            <div class="flex flex-wrap items-center justify-between gap-3">
              <div class="flex flex-wrap items-center gap-3"><strong>{method === "ocr" ? "Accès à l’écran et accessibilité" : "Accessibilité"}</strong><span class="rounded-full border px-3 py-1 text-xs font-semibold" style:color={!$runtime ? 'hsl(var(--muted-foreground))' : $runtime.permission === 'granted' ? 'var(--ok)' : 'var(--warn)'}>{$runtime ? ($runtime.permission === 'granted' ? 'Autorisé' : 'À autoriser') : 'non mesuré'}</span></div>
              {#if $runtime && permissionAwaited}<Button on:click={() => $runtime && handlePermissionLink($runtime.permission)}>Ouvrir les Préférences Système</Button>{/if}
            </div>
          </section>
          {#if method === "journal"}<section class="settings-card"><h2 class="section-title">Signal du tour</h2>{#if signalView}<p role="status">{signalView.text}</p>{:else}<p>État non mesuré</p>{/if}<button type="button" class="instruction-summary" on:click={() => openSetup()}>Ouvrir la mise en route</button></section>{:else}<section class="settings-card"><h2 class="section-title">Lecture de l'écran</h2>{#each $runtime?.windows ?? [] as window}<p>{window.character_name} · {!window.screen ? "Combat non mesuré" : window.screen.in_fight ? "En combat" : "Hors combat"} · {!window.screen ? "Passer non mesuré" : window.screen.pass_visible ? "Passer reconnu" : "Passer non reconnu"} · Écart : {window.screen?.pass_similarity == null ? "non mesuré" : window.screen.pass_similarity.toFixed(2)} / tolérance {($config?.detection.match_threshold ?? 0).toFixed(2)} · Nom lu : {window.screen?.name_read ?? "non mesuré"}</p>{/each}{#if $runtime?.ocr_models_missing}<p>Modèles absents : placez text-detection.rten et text-recognition.rten dans ~/.cache/ocrs/.</p>{/if}</section>{/if}
          <section class="settings-card"><h2 class="section-title">Fenêtres Wakfu</h2>{#if $runtime?.windows.length}<ul>{#each $runtime.windows as window}<li>{window.character_name} · {window.is_player_turn ? "Son tour" : "En attente"} · {window.in_fight ? "En combat" : "Hors combat"}</li>{/each}</ul>{:else}<p>Aucune fenêtre Wakfu détectée.</p>{/if}</section>
        </TabsContent>

        <TabsContent value="journal" className="min-h-0 flex-1 overflow-y-auto border-none p-4">
          <section class="settings-card">
            <div class="mb-3 flex flex-wrap items-center justify-between gap-2"><h2 class="section-title !mb-0">Journal de WakFocus</h2><Button variant="ghost" on:click={copyJournal}>Copier le journal</Button></div>
            {#if $logs.length === 0}<p class="text-sm text-muted-foreground">Rien pour l'instant. Le journal se remplit quand un tour commence.</p>
            {:else}<ol class="journal-list">{#each $logs as entry}{@const line = describeLogLine(entry)}<li><time class="num">{line.time}</time><span>{line.text}</span></li>{/each}</ol>{/if}
          </section>
        </TabsContent>
      </Tabs>
    {/if}
    <!-- Both constants are injected by Vite `define` (vite-env.d.ts). -->
    <!-- svelte-ignore missing-declaration -->
    <footer class="build-version num" title="Version de WakFocus" data-build-version>{buildLabel(__WAKFOCUS_VERSION__, __WAKFOCUS_COMMIT__)}</footer>
  </div>

  {#if setupOpen}<Setup initialStep={setupInitialStep} on:close={closeSetup} />{/if}
  <Toaster />
</div>
<style>
.titlebar { position:relative; background:linear-gradient(90deg, color-mix(in srgb, var(--wakfu-accent) 15%, transparent), color-mix(in srgb, #a663db 14%, transparent)); }
/* Le dither s'arrête 24 px avant les boutons de fenêtre (8 px de marge + 2 × 28 px + 4 px d'écart = 68 px). */
.titlebar::before { content:""; position:absolute; inset:0 92px 0 46%; pointer-events:none; background:var(--dz-accent-2) 0 0 / 8px 8px; mask:linear-gradient(90deg,transparent,#000 70%,transparent); opacity:.5; }
.title-btn { color:hsl(var(--muted-foreground)); transition:background-color .15s ease, color .15s ease; }
.title-btn:hover, .title-btn:focus-visible { background:color-mix(in srgb, hsl(var(--foreground)) 12%, transparent); color:hsl(var(--foreground)); }
.title-btn:active { background:color-mix(in srgb, hsl(var(--foreground)) 18%, transparent); }
.title-close:hover, .title-close:focus-visible { background:#e5484d; color:#fff; }
.title-close:active { background:#c93d42; }
.build-version { flex:none; padding:2px 14px; border-top:1px solid hsl(var(--border)); text-align:right; font-size:11px; line-height:13px; color:hsl(var(--muted-foreground)); user-select:text; -webkit-user-select:text; }
.section-title { font-family: "Bricolage Grotesque", sans-serif; font-size:1rem; font-weight:700; margin-bottom:10px; }
.now-heading { display:flex; align-items:center; justify-content:space-between; gap:8px; flex-wrap:wrap; }
.attention { display:flex; align-items:center; gap:6px; font-size:12px; }
.now-grid { display:grid; grid-template-columns:repeat(auto-fit,minmax(150px,1fr)); gap:10px; }
.fig, .settings-card { min-width:0; border:1px solid hsl(var(--border)); border-radius:10px; background:hsl(var(--card)); padding:14px; }
.fig { display:flex; flex-direction:column; gap:4px; min-height:92px; }
.fig-label, .setting-row small { color:hsl(var(--muted-foreground)); font-size:12px; }
.figure { color:var(--wakfu-accent); font-size:22px; }
.win-tile.turn { border-color:hsl(var(--primary)); box-shadow:inset 4px 0 hsl(var(--primary)); }
.win-tile :global(button) { margin-top:auto; padding-inline:4px; font-size:11px; }
.settings-grid { display:grid; grid-template-columns:minmax(0,3fr) minmax(0,2fr); gap:14px; align-items:start; }
:global(#panel-ocr input:not([type=radio])) { min-height:44px; }
@media (min-width:701px) { .fig { min-height:76px; padding:8px 14px; } .settings-card { padding:10px 14px; } }
:global(.panel-cards > * + *) { margin-top:14px; }
.setting-row { display:flex; min-height:44px; align-items:center; gap:16px; border-bottom:1px solid hsl(var(--border)); }
.setting-row > span { flex:1; display:grid; gap:2px; font-size:14px; }
.todo { padding:12px 14px 12px 25px; border:1px solid hsl(var(--border)); border-left:8px solid hsl(var(--primary)); border-radius:10px; background:hsl(var(--card)); margin-top:12px; }
.todo h2 { font-family:"Bricolage Grotesque",sans-serif; font-weight:700; margin-bottom:6px; }
.todo > div { display:flex; gap:12px; align-items:center; justify-content:space-between; }
.journal-list { display:grid; gap:4px; }
.journal-list li { display:flex; gap:12px; padding:8px; border-left:2px solid hsl(var(--border)); overflow-wrap:anywhere; }
.history-bar { position:relative; background:var(--bar-color); }
.journal-list time { color:hsl(var(--muted-foreground)); }
:global(#panel-statistiques input:not([type=color])), :global(#panel-diagnostic input:not([type=color])) { min-height:46px; }
:global(#panel-kikimeter section), :global(#panel-diagnostic section), :global(#panel-statistiques aside), :global(#panel-statistiques section) { background-color:hsl(var(--card)); border-color:hsl(var(--border)); }
:global(.light #panel-statistiques button.text-muted-foreground) { color:hsl(var(--foreground)); }
:global(.light #panel-statistiques .text-red-300), :global(.light #panel-statistiques .text-red-200), :global(.light #panel-statistiques .text-red-100) { color:var(--danger); }
:global(.light #panel-statistiques .text-amber-300), :global(.light #panel-statistiques .text-amber-200) { color:var(--warn); }
:global(.light #panel-statistiques .text-emerald-300), :global(.light #panel-statistiques .text-emerald-200) { color:var(--ok); }
@media (max-width:700px) { .settings-grid { grid-template-columns:1fr; } .todo > div { flex-wrap:wrap; } }
.method-row { padding: 4px 0; display:flex; flex-wrap:wrap; align-items:center; gap:4px 10px; }
.method-row > div:first-child { flex:1; min-width:180px; display:grid; font-size:14px; } .method-row small { font-size:12px; color:hsl(var(--muted-foreground)); }
.method-options { display:flex; border:1px solid hsl(var(--border)); border-radius:8px; overflow:hidden; } .method-options label { position:relative; } .method-options input { position:absolute; opacity:0; } .method-options span { min-height:44px; display:flex; align-items:center; padding:0 10px; font-size:12px; cursor:pointer; } .method-options input:checked + span { background:hsl(var(--primary)); color:hsl(var(--primary-foreground)); } .method-options input:focus-visible + span { outline:2px solid var(--focus); outline-offset:-3px; }
.signal { display:flex; align-items:center; gap:7px; font-size:12px; margin:4px 0; }
.signal-dot { width:8px; height:8px; flex:none; border-radius:50%; background:hsl(var(--muted-foreground)); }
.signal-dot.warning { background:var(--warn); } .signal-dot.success { background:var(--ok); } .signal-dot.error { background:var(--danger); }
.instruction-summary { cursor:pointer; min-height:44px; display:flex; align-items:center; font-size:12px; text-decoration:underline; }
</style>