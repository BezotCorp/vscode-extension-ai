# BezotCorp AI — Travaux restants

[Documentation](../docs_index.md) · [English](../en/todo.md)

Ce document suit uniquement le travail encore ouvert.

## Types d'espaces de travail non pris en charge

- Permettre l'utilisation de l'extension et de ses outils dans les environnements de développement distants.
- Permettre l'utilisation de l'extension dans les espaces de travail sans accès direct aux fichiers sur disque.

## Backend personnalisé

- Ajouter la prise en charge des outils au fournisseur de backend personnalisé.

## Architecture de persistance

- Séparer la logique métier des mécanismes de persistance.
- Migrer la persistance existante des conversations et des permissions vers la nouvelle architecture.

## Mémoire persistante

Référence : [memory_ai_system.md](memory_ai_system.md).

- Implémenter le sous-système de mémoire persistante en Rust.
- Implémenter l'exécutable du moteur de stockage.
- Implémenter l'exécutable du moteur de consolidation symbolique.
- Implémenter l'exécutable du moteur symbolique de préparation du contexte.
- Implémenter le stockage durable avec identités, ordre temporel et provenance.
- Implémenter les branches et révisions de conversations.
- Implémenter les niveaux de mémoire Restreinte, Étendue, Avancée et Universelle.
- Implémenter la consolidation symbolique incrémentale en préservant les originaux conservés.
- Implémenter la préparation symbolique du contexte, la recherche et la réinjection.
- Intégrer la capture mémorielle aux conversations, outils, MCP et permissions.
- Implémenter les mécanismes de budget disque et de rétention.
- Implémenter la consultation et la configuration de la mémoire dans VS Code.

---

[← Retour au guide de développement (anglais)](../../FOR_DEVELOPERS.md)
