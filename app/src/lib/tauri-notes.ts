import { invoke } from "./tauri-core";

export type NoteTreeItem = { path: string; title: string; summary: string; source: string; created_at: string; updated_at: string };
export type NoteNotebook = { name: string; color: string };
export type VaultNote = { path: string; title: string; body: string; summary: string; source: string; created_at: string; updated_at: string };
export type NoteOverwriteProposal = { path: string; title: string; expected_old_body: string; proposed_body: string; summary: string; diff: string };
export type NoteSearchHit = { note: NoteTreeItem; score: number };
export type CalendarEvent = { slug: string; title: string; start: string; end: string; body: string };

export const listNotesTree = () => invoke<NoteTreeItem[]>("list_notes_tree");
export const listNoteNotebooks = () => invoke<NoteNotebook[]>("list_note_notebooks");
export const createNoteNotebook = (name: string, color: string) => invoke<NoteNotebook>("create_note_notebook", { name, color });
export const getNote = (path: string) => invoke<VaultNote>("get_note", { path });
export const createNote = (path: string, title: string, body = "", summary?: string) => invoke<VaultNote>("create_note", { path, title, body, summary, source: "manual" });
export const renameNote = (path: string, title: string) => invoke<VaultNote>("rename_note", { path, title });
export const deleteNote = (path: string) => invoke<void>("delete_note", { path });
export const moveNote = (oldPath: string, newPath: string) => invoke<VaultNote>("move_note", { oldPath, newPath });
export const proposeNoteOverwrite = (path: string, body: string, summary?: string) => invoke<NoteOverwriteProposal>("propose_note_overwrite", { path, body, summary });
export const applyNoteOverwrite = (path: string, expectedOldBody: string, body: string, summary?: string) => invoke<VaultNote>("apply_note_overwrite", { path, expectedOldBody, body, summary });
export const searchNotes = (query: string, limit?: number) => invoke<NoteSearchHit[]>("search_notes", { query, limit });
