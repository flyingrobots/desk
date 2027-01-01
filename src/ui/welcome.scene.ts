// Generated from welcome.graphql by npm run compile:ui.
import type { UiSceneIr } from '@flyingrobots/bijou';

export const welcomeScene = {
  "irVersion": "ui-scene-ir/1",
  "id": "desk.welcome",
  "sourceHash": "sha256:65c7a2a500ea878f472a6bd23075b5d685dded0a0b92b4c4363e2f01feb3f014",
  "rootNodeId": "desk.welcome.root",
  "nodes": [
    {
      "id": "desk.welcome.root",
      "kind": "group",
      "component": "DeskWelcome",
      "children": [
        "desk.welcome.brand",
        "desk.welcome.enter"
      ],
      "metadata": {
        "artifactVersion": "bijou-block/1",
        "sourceTypeName": "DeskWelcome"
      }
    },
    {
      "id": "desk.welcome.brand",
      "kind": "text",
      "component": "DeskWelcome",
      "parentId": "desk.welcome.root",
      "layout": {
        "x": 2,
        "y": 1
      },
      "text": {
        "kind": "i18n",
        "key": "desk.welcome.brand",
        "fallback": "Desk"
      },
      "metadata": {
        "graphqlField": "brand",
        "graphqlType": "String!"
      },
      "style": {
        "fg": {
          "token": "semantic.desk.title"
        }
      }
    },
    {
      "id": "desk.welcome.enter",
      "kind": "text",
      "component": "DeskWelcome",
      "parentId": "desk.welcome.root",
      "layout": {
        "x": 2,
        "y": 3
      },
      "text": {
        "kind": "i18n",
        "key": "desk.welcome.enter",
        "fallback": "Enter Desk"
      },
      "metadata": {
        "graphqlField": "enter",
        "graphqlType": "String!"
      },
      "style": {
        "fg": {
          "token": "semantic.desk.button"
        }
      },
      "actions": [
        "welcome.enter"
      ]
    }
  ],
  "bindings": [],
  "actions": [
    {
      "id": "welcome.enter",
      "command": "welcome.enter",
      "keybindings": [
        "enter"
      ],
      "label": {
        "kind": "i18n",
        "key": "desk.welcome.enter",
        "fallback": "Enter Desk"
      },
      "targetNodeId": "desk.welcome.enter"
    }
  ],
  "tokenUses": [
    {
      "nodeId": "desk.welcome.brand",
      "slot": "fg",
      "token": "semantic.desk.title"
    },
    {
      "nodeId": "desk.welcome.enter",
      "slot": "fg",
      "token": "semantic.desk.button"
    }
  ],
  "i18nUses": [
    {
      "nodeId": "desk.welcome.brand",
      "key": "desk.welcome.brand"
    },
    {
      "nodeId": "desk.welcome.enter",
      "key": "desk.welcome.enter"
    },
    {
      "actionId": "welcome.enter",
      "key": "desk.welcome.enter"
    }
  ],
  "sourceMap": [
    {
      "nodeId": "desk.welcome.brand",
      "source": "src/ui/welcome.graphql#type.DeskWelcome.field.brand"
    },
    {
      "nodeId": "desk.welcome.enter",
      "source": "src/ui/welcome.graphql#type.DeskWelcome.field.enter"
    }
  ],
  "targetProfiles": [
    {
      "kind": "bijou-terminal",
      "cols": 64,
      "rows": 14
    }
  ],
  "portability": {
    "level": "portable"
  }
} satisfies UiSceneIr;
