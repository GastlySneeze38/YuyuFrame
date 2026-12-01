/**
 * Les images de l'écran « Soutenir » (`MembershipContent.tsx`). Tant qu'une
 * image vaut `null`, l'écran dessine une maquette à sa place : l'écran est
 * complet sans elles.
 *
 * Pour en poser une : déposer le fichier dans `src/assets/support/`, l'importer
 * ici (`import syncPhone from '@/assets/support/sync-phone.webp'`) et le
 * mettre à la place du `null`.
 *
 * - `syncPhone` : capture du launcher sur téléphone, en portrait (≈ 9:19,5).
 * - `syncPc` : capture du launcher sur PC, en paysage (16:10).
 * - `tournaments` : trois images de tournoi, en paysage (16:9).
 */
export const SUPPORT_IMAGES: {
  syncPhone: string | null
  syncPc: string | null
  tournaments: (string | null)[]
} = {
  syncPhone: null,
  syncPc: null,
  tournaments: [null, null, null],
}
