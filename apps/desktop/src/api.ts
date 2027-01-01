import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open, save } from "@tauri-apps/plugin-dialog";
import type { Content } from "./types/Content";
import type { Creation } from "./types/Creation";
import type { Draft } from "./types/Draft";
import type { Event } from "./types/Event";
import type { OpenCampaign } from "./types/OpenCampaign";
import type { Preview } from "./types/Preview";
import type { Saved } from "./types/Saved";
import type { Step } from "./types/Step";

const filters = [{ name: "Dataslab campaign", extensions: ["slab"] }];

export const content = () => invoke<Content>("content");
export const currentCampaign = () => invoke<OpenCampaign | null>("current_campaign");
export const createCampaign = (path: string, name: string) => invoke<OpenCampaign>("create_campaign", { path, name });
export const openCampaign = (path: string) => invoke<OpenCampaign>("open_campaign", { path });
export const closeCampaign = () => invoke<null>("close_campaign");
export const addCharacter = () => invoke<Draft>("add_character");
export const readCharacter = (id: number) => invoke<Draft>("read_character", { id });
export const saveCharacter = (id: number, revision: number, creation: Creation) =>
  invoke<Saved>("save_character", { id, revision, creation });
export const previewEvent = (id: number, event: Event) => invoke<Preview>("preview_event", { id, event });
export const recordEvent = (id: number, revision: number, event: Event) =>
  invoke<Draft>("record_event", { id, revision, event });
export const deleteCharacter = (id: number, revision: number) =>
  invoke<OpenCampaign>("delete_character", { id, revision });

/** Without a step, everything is chosen. */
export const randomChoices = (creation: Creation, step: Step | null) =>
  invoke<Creation>("random_choices", { creation, step });

/** `null` if the dialog was cancelled. */
export const askWhereToSave = (defaultPath: string) => save({ title: "New campaign", defaultPath, filters });
export const askWhatToOpen = () => open({ title: "Open a campaign", multiple: false, directory: false, filters });

/** Asks before the window closes. Returns how to stop asking. */
export const beforeClosing = (mayClose: () => Promise<boolean>) =>
  getCurrentWindow().onCloseRequested(async (event) => {
    if (!(await mayClose())) event.preventDefault();
  });

/** Asks `beforeClosing` again. */
export const closeWindow = () => getCurrentWindow().close();
