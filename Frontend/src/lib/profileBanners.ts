// Les bannières de profil que le launcher sait dessiner. Ce sont des dégradés
// et non des images envoyées par les joueurs : rien à modérer.
//
// Une bannière nouvelle se dessine ICI d'abord, puis s'ajoute au back-office
// (`LAUNCHER_BANNERS` de `Server/Admin/Backend/src/competitive/cosmetics.rs`
// et l'aperçu `Server/Admin/Frontend/src/lib/cosmetics.ts`) ; elle se propose
// ensuite depuis Compétitif → Bibliothèque (offerte ou à débloquer dans le
// passe). Le serveur ne connaît que ce que la bibliothèque contient.
// `ACCENTS` ne sert plus que de repli face à une API sans bibliothèque : les
// couleurs s'ajoutent librement dans le back-office.

export const BANNERS: Record<string, string> = {
  aurora: 'radial-gradient(120% 140% at 15% 0%, #3ee6b8aa, transparent 60%), radial-gradient(90% 120% at 90% 20%, #7b72e9cc, transparent 60%), linear-gradient(135deg, #10233a, #1b1440)',
  sunset: 'linear-gradient(160deg, #ff8a5c 0%, #e8487a 45%, #5b2a86 100%)',
  ocean: 'radial-gradient(100% 120% at 80% 0%, #5ad1ff99, transparent 60%), linear-gradient(160deg, #0c4a6e, #0b1f3a)',
  forest: 'radial-gradient(90% 120% at 20% 0%, #8ee06f88, transparent 60%), linear-gradient(160deg, #1f5b3a, #0f2418)',
  nether: 'radial-gradient(90% 120% at 70% 100%, #ff7a2aaa, transparent 60%), linear-gradient(160deg, #6b1414, #2a0707)',
  end: 'radial-gradient(80% 110% at 30% 20%, #d7c6ff55, transparent 60%), linear-gradient(160deg, #2a1d4a, #0d0a17)',
  night: 'radial-gradient(60% 80% at 80% 10%, #f5f3ff33, transparent 60%), linear-gradient(180deg, #0b1230, #05060f)',
  candy: 'linear-gradient(135deg, #ff9ad5 0%, #b28dff 50%, #7fd3ff 100%)',
  gold: 'radial-gradient(90% 120% at 25% 0%, #fff2b366, transparent 60%), linear-gradient(150deg, #c9922e, #5a3b0c)',
  mono: 'linear-gradient(160deg, #3a3a44, #141418)',
  // Hiver (calendrier de l'avent 2026). Les motifs répétés (neige, guirlande)
  // portent leur taille dans le raccourci `background` (`0 0/34px 34px`) :
  // toutes ces valeurs vont dans `background`, jamais dans `backgroundImage`.
  snowfall: 'radial-gradient(circle at 20% 30%, #ffffffcc 0 1.5px, transparent 2px) 0 0/34px 34px, radial-gradient(circle at 70% 65%, #ffffff80 0 1px, transparent 1.5px) 0 0/22px 22px, linear-gradient(180deg, #1d3557, #0b1426)',
  pine: 'radial-gradient(90% 120% at 80% 0%, #9be3b455, transparent 60%), repeating-linear-gradient(120deg, #ffffff08 0 2px, transparent 2px 14px), linear-gradient(160deg, #14532d, #052e16)',
  hearth: 'radial-gradient(80% 120% at 50% 115%, #ffb347cc, transparent 60%), radial-gradient(60% 80% at 50% 105%, #ff5e3a99, transparent 70%), linear-gradient(180deg, #2b1208, #120604)',
  frost: 'radial-gradient(100% 120% at 0% 0%, #e0f7ffcc, transparent 55%), radial-gradient(80% 100% at 100% 100%, #7cc8ff66, transparent 60%), linear-gradient(150deg, #9fd3ef, #3a6f9a)',
  gingerbread: 'radial-gradient(circle at 50% 50%, #fff3e033 0 2px, transparent 2.5px) 0 0/18px 18px, linear-gradient(150deg, #c8783c, #6b3a17)',
  candycane: 'linear-gradient(180deg, #ffffff1a, #00000066), repeating-linear-gradient(135deg, #c92a3a 0 14px, #ece9e4 14px 28px)',
  polar: 'radial-gradient(70% 90% at 30% 10%, #5eead455, transparent 60%), radial-gradient(60% 80% at 80% 0%, #a78bfa44, transparent 60%), radial-gradient(circle at 60% 40%, #ffffffaa 0 1px, transparent 1.5px) 0 0/26px 26px, linear-gradient(180deg, #071a2e, #02060d)',
  garland: 'radial-gradient(circle at 50% 30%, #ffd166 0 3px, transparent 3.5px) 0 0/48px 40px, radial-gradient(circle at 50% 30%, #ef476f 0 3px, transparent 3.5px) 24px 0/48px 40px, radial-gradient(circle at 50% 30%, #6ee7b7 0 3px, transparent 3.5px) 12px 20px/48px 40px, linear-gradient(180deg, #0f2a1d, #08150f)',
}

export const BANNER_IDS = Object.keys(BANNERS)

/** Couleurs d'accent proposées (le serveur accepte n'importe quel #rrggbb). */
export const ACCENTS = ['#7b72e9', '#3ba55d', '#5ad1ff', '#f5b74a', '#ff6b8b', '#e8487a', '#b28dff', '#e5e7eb']

/** Le fond du bandeau : la bannière choisie, sinon un dégradé de la couleur donnée. */
export function bannerBackground(banner: string | null, fallbackColor: string): string {
  if (banner && BANNERS[banner]) return BANNERS[banner]
  return `linear-gradient(135deg, ${fallbackColor}66, ${fallbackColor}14 75%)`
}
