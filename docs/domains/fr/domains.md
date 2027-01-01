# Domaines et sous-domaines

[← Retour à la documentation générale](../../README.md) · [Choix de la langue](../README.md)

Ce document définit la classification fonctionnelle des issues
de BezotCorp AI.

Les règles communes sont définies dans les
[conventions de gestion des issues de BezotCorp](https://github.com/BezotCorp/.github/blob/main/docs/issue-management.md).

Les domaines et sous-domaines décrivent des responsabilités
fonctionnelles, indépendamment du statut, de la nature, de la
hiérarchie et de la structure d'implémentation des issues.

## Artificial intelligence

Label : `domain: artificial intelligence`

Couvre les capacités d'intelligence artificielle et leur
intégration dans l'application.

| Sous-domaine                    | Responsabilité                                                           |
| ------------------------------- | ------------------------------------------------------------------------ |
| `subdomain: model integration`  | Fournisseurs d'IA, intégration des modèles et capacités des modèles.     |
| `subdomain: context and memory` | Gestion du contexte, mémoire persistante, consolidation et récupération. |

## Application services

Label : `domain: application services`

Couvre les services nécessaires au fonctionnement de l'application.

| Sous-domaine                 | Responsabilité                                                            |
| ---------------------------- | ------------------------------------------------------------------------- |
| `subdomain: data management` | Persistance, stockage et gestion du cycle de vie des données.             |
| `subdomain: security`        | Permissions, autorisation, authentification et protection des ressources. |
| `subdomain: communication`   | Protocoles de communication, transports et connectivité des services.     |

## Development environments

Label : `domain: development environments`

Couvre la compatibilité de l'application avec les environnements
de développement.

| Sous-domaine                       | Responsabilité                                                       |
| ---------------------------------- | -------------------------------------------------------------------- |
| `subdomain: workspace integration` | Espaces de travail locaux, distants et virtuels et leur intégration. |

## Software engineering

Label : `domain: software engineering`

Couvre le développement, la génération, la validation et la
distribution des logiciels.

| Sous-domaine                    | Responsabilité                                                                  |
| ------------------------------- | ------------------------------------------------------------------------------- |
| `subdomain: code generation`    | Transpilation de langages et génération de code source.                         |
| `subdomain: release management` | Analyse des versions, préparation des publications, empaquetage et publication. |

## Classification

Une issue peut concerner plusieurs domaines et sous-domaines.

Chaque sous-domaine attribué doit être accompagné du label
de son domaine correspondant.

Par exemple, un travail concernant la sécurité des communications
peut utiliser :

```text
domain: application services
subdomain: communication
subdomain: security
```

La taxonomie décrit des responsabilités plutôt que des bibliothèques,
paquets, exécutables ou répertoires individuels.

---

[Guide de contribution](../../../CONTRIBUTING.md)
