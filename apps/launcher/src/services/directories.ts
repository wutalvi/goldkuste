import { open } from "@tauri-apps/plugin-dialog";

export async function selectDirectory(
    title: string,
    defaultPath?: string
): Promise<string | null> {
    const selected = await open({
        title,
        directory: true,
        multiple: false,
        defaultPath: defaultPath || undefined,
    });

    return typeof selected === "string"
        ? selected
        : null;
}
