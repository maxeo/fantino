// Risposte dei comandi degli agenti: riuscite, non riuscite, o che arrivano più tardi (REQ-382, REQ-399).

export interface Reply { ok: boolean; testo: string; avviso?: string; dati?: unknown }
/** Risposta che arriva alla fine di un'operazione già partita, come la compilazione di `compila`: intanto si eseguono i
 * comandi successivi (REQ-380). */
export interface Later { later: Promise<Reply> }

export const done = (testo: string, dati?: unknown, avviso?: string): Reply => ({ ok: true, testo, dati, avviso });
export const failed = (testo: string, dati?: unknown): Reply => ({ ok: false, testo, dati });
/** Errore che diventa la risposta del comando. */
export class Refused extends Error {}
export const refuse = (text: string): never => { throw new Refused(text); };
