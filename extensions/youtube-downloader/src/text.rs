// Made by Nordan
//! What the downloader says, in the eight languages of WindowCraft. Each `{}`
//! is filled in order by `fill`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Text {
    pub no_link: &'static str,
    pub not_youtube: &'static str,
    /// Tool, megabytes received, megabytes in all.
    pub fetching: &'static str,
    /// Tool, megabytes received.
    pub fetching_unknown: &'static str,
    pub unpacking: &'static str,
    pub video_part: &'static str,
    pub sound: &'static str,
    pub converting: &'static str,
    pub cleaning: &'static str,
    /// File name, folder.
    pub saved: &'static str,
    /// Tool, reason.
    pub tool_failed: &'static str,
    pub yt_dlp_failed: &'static str,
    pub nothing_saved: &'static str,
}

impl Text {
    pub fn for_tag(tag: &str) -> Self {
        match tag {
            "pl" => Self {
                no_link: "Wklej link do YouTube.",
                not_youtube: "To nie jest link do YouTube.",
                fetching: "Pobieranie {}: {} z {} MB",
                fetching_unknown: "Pobieranie {}: {} MB",
                unpacking: "Rozpakowywanie {}",
                video_part: "Pobieranie filmu, część {}",
                sound: "Pobieranie dźwięku",
                converting: "Zapisywanie pliku",
                cleaning: "Usuwanie metadanych",
                saved: "Zapisano {} w {}",
                tool_failed: "Nie udało się pobrać {}: {}",
                yt_dlp_failed: "yt-dlp przerwał pobieranie: {}",
                nothing_saved: "yt-dlp zakończył pracę, ale nie zapisał pliku.",
            },
            "de" => Self {
                no_link: "Fügen Sie einen YouTube-Link ein.",
                not_youtube: "Das ist kein YouTube-Link.",
                fetching: "{} wird geladen: {} von {} MB",
                fetching_unknown: "{} wird geladen: {} MB",
                unpacking: "{} wird entpackt",
                video_part: "Video wird geladen, Teil {}",
                sound: "Ton wird geladen",
                converting: "Datei wird gespeichert",
                cleaning: "Metadaten werden entfernt",
                saved: "{} wurde in {} gespeichert",
                tool_failed: "{} konnte nicht geladen werden: {}",
                yt_dlp_failed: "yt-dlp hat den Download abgebrochen: {}",
                nothing_saved: "yt-dlp ist fertig, hat aber keine Datei gespeichert.",
            },
            "fr" => Self {
                no_link: "Collez un lien YouTube.",
                not_youtube: "Ce n'est pas un lien YouTube.",
                fetching: "Téléchargement de {} : {} sur {} Mo",
                fetching_unknown: "Téléchargement de {} : {} Mo",
                unpacking: "Décompression de {}",
                video_part: "Téléchargement de la vidéo, partie {}",
                sound: "Téléchargement du son",
                converting: "Enregistrement du fichier",
                cleaning: "Suppression des métadonnées",
                saved: "{} enregistré dans {}",
                tool_failed: "Impossible de télécharger {} : {}",
                yt_dlp_failed: "yt-dlp a arrêté le téléchargement : {}",
                nothing_saved: "yt-dlp a terminé sans enregistrer de fichier.",
            },
            "es" => Self {
                no_link: "Pega un enlace de YouTube.",
                not_youtube: "Esto no es un enlace de YouTube.",
                fetching: "Descargando {}: {} de {} MB",
                fetching_unknown: "Descargando {}: {} MB",
                unpacking: "Descomprimiendo {}",
                video_part: "Descargando el vídeo, parte {}",
                sound: "Descargando el sonido",
                converting: "Guardando el archivo",
                cleaning: "Eliminando metadatos",
                saved: "{} guardado en {}",
                tool_failed: "No se pudo descargar {}: {}",
                yt_dlp_failed: "yt-dlp detuvo la descarga: {}",
                nothing_saved: "yt-dlp terminó, pero no guardó ningún archivo.",
            },
            "it" => Self {
                no_link: "Incolla un link di YouTube.",
                not_youtube: "Questo non è un link di YouTube.",
                fetching: "Download di {}: {} di {} MB",
                fetching_unknown: "Download di {}: {} MB",
                unpacking: "Estrazione di {}",
                video_part: "Download del video, parte {}",
                sound: "Download dell'audio",
                converting: "Salvataggio del file",
                cleaning: "Rimozione dei metadati",
                saved: "{} salvato in {}",
                tool_failed: "Impossibile scaricare {}: {}",
                yt_dlp_failed: "yt-dlp ha interrotto il download: {}",
                nothing_saved: "yt-dlp ha finito, ma non ha salvato nessun file.",
            },
            "pt-BR" => Self {
                no_link: "Cole um link do YouTube.",
                not_youtube: "Isto não é um link do YouTube.",
                fetching: "Baixando {}: {} de {} MB",
                fetching_unknown: "Baixando {}: {} MB",
                unpacking: "Extraindo {}",
                video_part: "Baixando o vídeo, parte {}",
                sound: "Baixando o som",
                converting: "Salvando o arquivo",
                cleaning: "Removendo metadados",
                saved: "{} salvo em {}",
                tool_failed: "Não foi possível baixar {}: {}",
                yt_dlp_failed: "O yt-dlp parou o download: {}",
                nothing_saved: "O yt-dlp terminou, mas não salvou nenhum arquivo.",
            },
            "uk" => Self {
                no_link: "Вставте посилання на YouTube.",
                not_youtube: "Це не посилання на YouTube.",
                fetching: "Завантаження {}: {} з {} МБ",
                fetching_unknown: "Завантаження {}: {} МБ",
                unpacking: "Розпакування {}",
                video_part: "Завантаження відео, частина {}",
                sound: "Завантаження звуку",
                converting: "Збереження файлу",
                cleaning: "Видалення метаданих",
                saved: "{} збережено в {}",
                tool_failed: "Не вдалося завантажити {}: {}",
                yt_dlp_failed: "yt-dlp зупинив завантаження: {}",
                nothing_saved: "yt-dlp завершив роботу, але не зберіг файл.",
            },
            _ => Self {
                no_link: "Paste a YouTube link.",
                not_youtube: "This is not a YouTube link.",
                fetching: "Downloading {}: {} of {} MB",
                fetching_unknown: "Downloading {}: {} MB",
                unpacking: "Unpacking {}",
                video_part: "Downloading the video, part {}",
                sound: "Downloading the sound",
                converting: "Saving the file",
                cleaning: "Removing metadata",
                saved: "Saved {} in {}",
                tool_failed: "{} could not be downloaded: {}",
                yt_dlp_failed: "yt-dlp stopped the download: {}",
                nothing_saved: "yt-dlp finished but saved no file.",
            },
        }
    }
}

/// Puts `values` into the `{}` of `template`, in order.
pub fn fill(template: &str, values: &[&str]) -> String {
    let mut parts = template.split("{}");
    let mut text = parts.next().unwrap_or_default().to_owned();
    for (index, part) in parts.enumerate() {
        text.push_str(values.get(index).copied().unwrap_or_default());
        text.push_str(part);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_in_order_and_every_language_has_the_same_gaps() {
        assert_eq!(fill("Saved {} in {}", &["a.mp4", "C:\\x"]), "Saved a.mp4 in C:\\x");
        assert_eq!(fill("{} only", &[]), " only");
        let english = Text::for_tag("en");
        let gaps = |text: &str| text.matches("{}").count();
        for tag in ["pl", "de", "fr", "es", "it", "pt-BR", "uk"] {
            let other = Text::for_tag(tag);
            assert_ne!(other, english, "{tag}");
            for (a, b) in [
                (english.fetching, other.fetching),
                (english.fetching_unknown, other.fetching_unknown),
                (english.unpacking, other.unpacking),
                (english.video_part, other.video_part),
                (english.saved, other.saved),
                (english.tool_failed, other.tool_failed),
                (english.yt_dlp_failed, other.yt_dlp_failed),
            ] {
                assert_eq!(gaps(a), gaps(b), "{tag}: {b}");
            }
        }
        assert_eq!(Text::for_tag("xx"), english);
    }
}
