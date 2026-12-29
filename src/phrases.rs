//! Frases que se ven en la barra de carga en lugar del estado real.

/// Frases para un estado del núcleo; vacío si no tiene y hay que enseñar el texto real.
#[allow(clippy::too_many_lines)] // Es una tabla, no lógica.
pub fn for_stage(stage: &str) -> &'static [&'static str] {
    match stage {
        "Preparando descarga…" => &[
            "Ya voy, ya voy, no me grites…",
            "Fingiendo que trabajo…",
            "Levantando al servidor, que anda crudo…",
            "Cinco minutitos más, mamá…",
            "Poniéndome los pantalones para atenderte…",
            "Buscando a quién echarle la culpa si falla…",
            "Calentando motores y excusas…",
        ],
        "Buscando la última versión…" => &[
            "Viendo qué rompió el admin esta vez…",
            "Stalkeando al admin a ver si subió algo…",
            "Preguntando si ya arreglaron lo de ayer (no)…",
            "Leyendo el changelog que nadie lee…",
            "El admin dijo «ya casi» hace tres semanas…",
            "Revisando si el lag ya es una función oficial…",
            "Tocando la puerta del server, creo que se durmió…",
        ],
        "Descargando modpack…" | "Modpack en caché" => &[
            "Bajando cosas que tu mamá no aprobaría…",
            "Tu internet va en burro y el burro va cojo…",
            "Descarga legal, lo juro por mi creeper…",
            "¿Este es tu internet o el del vecino?…",
            "Dile a tu hermano que suelte el TikTok…",
            "Viene pesadito, como tu ex…",
            "Si se corta, sopla el módem…",
        ],
        "Comprobando mods…" => &[
            "Cacheando a los mods, manos contra la pared…",
            "Buscando al mod que te va a crashear a las 3 a. m.…",
            "Oliendo los mods a ver cuál ya caducó…",
            "Este mod trae cara de sospechoso…",
            "Pidiéndoles la identificación a los mods…",
            "Contando mods. Son demasiados. Busca ayuda…",
            "Separando a los mods que se andan peleando…",
        ],
        "Descargando mods…" => &[
            "Metiendo más mods, tu RAM ya está llorando…",
            "Otro mod de muebles, porque hacía muchísima falta…",
            "Tu PC pidió hablar con su abogado…",
            "Un mod más y despegamos…",
            "De estos vas a usar tres, no te hagas…",
            "Tu ventilador acaba de renunciar…",
            "Cambiando tus FPS por dragones, buen trato…",
        ],
        "Extrayendo overrides…" => &[
            "Moviendo cosas que no entiendo…",
            "Siguiendo un tutorial de un niño de 12 años…",
            "Si sobra un tornillo, tú no viste nada…",
            "Picándole a todo hasta que jale…",
            "Arreglando lo que nadie pidió arreglar…",
            "Leyendo el manual. Es broma, nadie lo lee…",
            "Lo pegué con cinta, aguanta…",
        ],
        "Recuperando tu sesión…" => &[
            "Tu cara me suena, ¿me debes dinero?…",
            "Checando si eres tú o tu hermanito…",
            "Ah, eres tú otra vez…",
            "¿Otra vez aquí? ¿Y la escuela?…",
            "Buscándote en la lista de los morosos…",
            "Me dijeron que ya lo ibas a dejar…",
            "Actúa normal, Microsoft nos está viendo…",
        ],
        "Preparando Minecraft…" | "Preparando instancia de Fabric…" => &[
            "Escondiendo tus diamantes de tus amigos…",
            "Borrando las pruebas de la última partida…",
            "Ve al baño ahora, luego no hay pausa…",
            "Avísale a tu familia que ya te perdieron…",
            "Quitando la lava que «alguien» puso en tu casa…",
            "Dándole de comer al perro que abandonaste…",
            "Dijiste «solo una horita», ajá…",
        ],
        "Descargando Java…" | "Instalando Java…" => &[
            "Instalando Java, perdóname por esto…",
            "Java quiere 3 mil millones de dispositivos y el tuyo…",
            "Echándole café a la compu, no lo hagas en casa…",
            "Java se va a comer tu RAM con todo y plato…",
            "Nadie quiere a Java, pero aquí estamos…",
            "No, no es JavaScript. No preguntes…",
            "Invocando a Java con velas y una gallina…",
        ],
        "Obteniendo datos de Fabric…" | "Combinando datos de Minecraft y Fabric…" => &[
            "Cosiendo Minecraft con hilo del chino…",
            "Juntando dos cosas que se odian…",
            "Si explota, fue Fabric…",
            "Mi abuela cose mejor que esto…",
            "Terapia de pareja para Minecraft y Fabric…",
            "No le digas a Forge que estamos aquí…",
            "Metiéndolo a la fuerza, algo tronó…",
        ],
        "Descargando Minecraft y Fabric…" => &[
            "Golpeando árboles como persona normal…",
            "Bajando cubos, cubos y más pinches cubos…",
            "Tranqui, la tarea era para mañana…",
            "Millones de cubos y vas a hacer una casa de tierra…",
            "Descargando al creeper que te va a arruinar el día…",
            "Nunca caves hacia abajo. Lo vas a hacer igual…",
            "Pagaste por un juego de cubos y volverías a hacerlo…",
        ],
        "Iniciando Minecraft…" => &[
            "Despídete de tu vida social…",
            "Si suena a turbina, es normal…",
            "Rezándole a Notch, digo, a Mojang…",
            "Si se congela, no lo mires feo…",
            "Agárrate, que esto truena o arranca…",
            "Tu cama ya te extraña…",
            "Última oportunidad de salir a tocar pasto…",
        ],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Textos de estado que aparecen en el código que mueve la barra de carga.
    fn stages() -> Vec<&'static str> {
        [
            include_str!("../crates/launcher-core/src/engine.rs"),
            include_str!("../crates/launcher-core/src/pack.rs"),
        ]
        .into_iter()
        .flat_map(|source| source.split('"'))
        .filter(|text| text.ends_with('…') && !text.contains('\n'))
        // Estos los pone la interfaz, no el núcleo.
        .chain([
            "Preparando descarga…",
            "Preparando Minecraft…",
            "Recuperando tu sesión…",
        ])
        .collect()
    }

    #[test]
    fn every_loading_stage_has_phrases() {
        assert!(stages().len() > 10);
        for stage in stages() {
            assert!(!for_stage(stage).is_empty(), "sin frases: {stage}");
        }
    }

    #[test]
    fn phrases_fit_in_the_smallest_window() {
        for stage in stages() {
            for phrase in for_stage(stage) {
                assert!(phrase.chars().count() <= 55, "no cabe: {phrase}");
            }
        }
    }

    #[test]
    fn unknown_stages_have_no_phrases() {
        assert_eq!(
            for_stage("Iniciando sesión con Microsoft…"),
            [] as [&str; 0]
        );
    }
}
