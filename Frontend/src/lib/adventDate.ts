import { formatDate } from '@/lib/format'
import { useStore } from '@/stores/useStore'

/** `AAAA-MM-JJ` → « 1 décembre », dans la langue de l'interface. Le jour est
 *  celui de Paris, déjà calculé par le serveur : on ne le décale pas (UTC). */
export function useAdventDayFormat() {
  const language = useStore((s) => s.language)
  const locale = language === 'sga' ? 'fr' : language
  return (date: string) => formatDate(`${date}T00:00:00Z`, locale, { day: 'numeric', month: 'long', timeZone: 'UTC' })
}
