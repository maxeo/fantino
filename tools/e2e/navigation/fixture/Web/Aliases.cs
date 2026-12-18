// Un alias con il nome del tipo a cui rimanda: la parte destra non vede gli alias del file.
using EventArgs = EventArgs; // vai EventArgs#2: nessuno: Nessuna dichiarazione di EventArgs nel progetto: può venire da .NET o da un pacchetto
using System.Collections.Generic; // vai Collections: nessuno: Collections è un namespace

namespace Sample.Web;

class Aliases { EventArgs e; } // vai EventArgs: nessuno: Nessuna dichiarazione di EventArgs nel progetto: può venire da .NET o da un pacchetto
