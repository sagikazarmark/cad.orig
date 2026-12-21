set ignore-comments := true

[private]
default:
    @just --list

summary:
    sh scripts/check425.sh summary

standalone:
    sh scripts/check425.sh standalone

external-consumer:
    sh scripts/check425.sh external-consumer

disposable-integration:
    sh scripts/check425.sh disposable-integration

profile-viewport:
    sh scripts/probe425.sh

viewport-workflows:
    actionlint .github/workflows/viewport.yaml projects/dioxus-viewport/.github/workflows/*.yaml
