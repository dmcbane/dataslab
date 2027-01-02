import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open, save } from "@tauri-apps/plugin-dialog";
import { language, t } from "./lang/words";
import type { Action } from "./types/Action";
import type { Checked } from "./types/Checked";
import type { Claim } from "./types/Claim";
import type { Content } from "./types/Content";
import type { Creation } from "./types/Creation";
import type { Draft } from "./types/Draft";
import type { Event } from "./types/Event";
import type { Import } from "./types/Import";
import type { OpenCampaign } from "./types/OpenCampaign";
import type { Paper } from "./types/Paper";
import type { PlayAnswer } from "./types/PlayAnswer";
import type { Preview } from "./types/Preview";
import type { Saved } from "./types/Saved";
import type { SavedSheet } from "./types/SavedSheet";
import type { SheetKind } from "./types/SheetKind";
import type { Start } from "./types/Start";
import type { Step } from "./types/Step";

const filters = () => [{ name: t("Dataslab campaign"), extensions: ["slab"] }];

export const content = () => invoke<Content>("content");
export const currentCampaign = () => invoke<OpenCampaign | null>("current_campaign");
export const createCampaign = (path: string, name: string) => invoke<OpenCampaign>("create_campaign", { path, name });
export const openCampaign = (path: string) => invoke<OpenCampaign>("open_campaign", { path });
export const renameCampaign = (name: string) => invoke<OpenCampaign>("rename_campaign", { name });
export const closeCampaign = () => invoke<null>("close_campaign");
/** A new one without `start`, or one that was read from elsewhere. */
export const addCharacter = (start: Start | null) => invoke<Draft>("add_character", { start });
export const readCharacter = (id: number) => invoke<Draft>("read_character", { id });
export const saveCharacter = (id: number, revision: number, start: Start) =>
  invoke<Saved>("save_character", { id, revision, start });
export const previewEvent = (id: number, event: Event) => invoke<Preview>("preview_event", { id, event });
export const recordEvent = (id: number, revision: number, event: Event) =>
  invoke<Draft>("record_event", { id, revision, event });
/** Without a reason, nothing that breaks a rule is done. */
export const play = (id: number, revision: number, action: Action, reason: string | null) =>
  invoke<PlayAnswer>("play", { id, revision, action, reason });
export const undoPlay = (id: number, revision: number) => invoke<Draft>("undo_play", { id, revision });
export const deleteCharacter = (id: number, revision: number) =>
  invoke<OpenCampaign>("delete_character", { id, revision });

/** Opens it in the computer's own program for PDFs. Answers with the letters that it can't show. */
export const printSheet = (id: number, paper: Paper, texts: boolean) =>
  invoke<string>("print_sheet", { id, paper, texts, language: language() });
export const saveSheet = (id: number, path: string, kind: SheetKind, texts: boolean) =>
  invoke<SavedSheet>("save_sheet", { id, path, kind, texts, language: language() });

/** Neither keeps anything of what it reads. */
export const readSheet = (path: string) => invoke<Import>("read_sheet", { path });
export const readLink = (link: string) => invoke<Import>("read_link", { link });
export const checkImport = (start: Start, claims: Claim[]) => invoke<Checked>("check_import", { start, claims });

/** The names of those that are installed. */
export const fonts = () => invoke<string[]>("fonts");

/** Without a step, everything is chosen. */
export const randomChoices = (creation: Creation, step: Step | null) =>
  invoke<Creation>("random_choices", { creation, step });

const suggested = (name: string) => invoke<string>("suggested", { name });

/** `null` if the dialog was cancelled. */
export const askWhereToSave = async (name: string) =>
  save({ title: t("New campaign"), defaultPath: await suggested(name), filters: filters() });
export const askWhereToSaveSheet = async (name: string, kind: "pdf" | "md") =>
  save({
    title: t(kind === "pdf" ? "Save the sheet as PDF" : "Save the sheet as a note"),
    defaultPath: await suggested(`${name}.${kind}`),
    filters: [kind === "pdf" ? { name: "PDF", extensions: ["pdf"] } : { name: "Markdown", extensions: ["md"] }],
  });
export const askWhatToOpen = () => open({ title: t("Open a campaign"), multiple: false, directory: false, filters: filters() });
export const askForSheet = () =>
  open({
    title: t("Import a character sheet"),
    multiple: false,
    directory: false,
    filters: [{ name: t("Character sheet"), extensions: ["pdf", "PDF"] }],
  });

/** Asks before the window closes. Returns how to stop asking. */
export const beforeClosing = (mayClose: () => Promise<boolean>) =>
  getCurrentWindow().onCloseRequested(async (event) => {
    if (!(await mayClose())) event.preventDefault();
  });

/** Asks `beforeClosing` again. */
export const closeWindow = () => getCurrentWindow().close();
