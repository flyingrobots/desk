// Generated from launchpad.graphql by npm run compile:ui.
import type { UiSceneIr } from '@flyingrobots/bijou';

export const launchpadScene = {
  "irVersion": "ui-scene-ir/1",
  "id": "desk.launchpad",
  "sourceHash": "sha256:81130b139af09234604426f4cc12a07a11e8e550b698f82d0dd928ff6404ab19",
  "rootNodeId": "desk.launchpad.root",
  "nodes": [
    {
      "id": "desk.launchpad.root",
      "kind": "group",
      "component": "DeskLaunchpad",
      "children": [
        "desk.launchpad.title",
        "desk.launchpad.compose",
        "desk.launchpad.files",
        "desk.launchpad.studio",
        "desk.launchpad.settings"
      ],
      "metadata": {
        "artifactVersion": "bijou-block/1",
        "sourceTypeName": "DeskLaunchpad"
      }
    },
    {
      "id": "desk.launchpad.title",
      "kind": "text",
      "component": "DeskLaunchpad",
      "parentId": "desk.launchpad.root",
      "layout": {
        "x": 2,
        "y": 1
      },
      "text": {
        "kind": "i18n",
        "key": "desk.launchpad.title",
        "fallback": "Workspace"
      },
      "metadata": {
        "graphqlField": "title",
        "graphqlType": "String!"
      },
      "style": {
        "fg": {
          "token": "semantic.desk.title"
        }
      }
    },
    {
      "id": "desk.launchpad.compose",
      "kind": "text",
      "component": "DeskLaunchpad",
      "parentId": "desk.launchpad.root",
      "layout": {
        "x": 2,
        "y": 3
      },
      "text": {
        "kind": "i18n",
        "key": "desk.launchpad.compose",
        "fallback": "Compose"
      },
      "metadata": {
        "graphqlField": "compose",
        "graphqlType": "String!"
      },
      "style": {
        "fg": {
          "token": "semantic.desk.button"
        }
      },
      "actions": [
        "launchpad.compose"
      ]
    },
    {
      "id": "desk.launchpad.files",
      "kind": "text",
      "component": "DeskLaunchpad",
      "parentId": "desk.launchpad.root",
      "layout": {
        "x": 2,
        "y": 5
      },
      "text": {
        "kind": "i18n",
        "key": "desk.launchpad.files",
        "fallback": "Project files"
      },
      "metadata": {
        "graphqlField": "files",
        "graphqlType": "String!"
      },
      "style": {
        "fg": {
          "token": "semantic.desk.button"
        }
      },
      "actions": [
        "launchpad.files"
      ]
    },
    {
      "id": "desk.launchpad.studio",
      "kind": "text",
      "component": "DeskLaunchpad",
      "parentId": "desk.launchpad.root",
      "layout": {
        "x": 2,
        "y": 7
      },
      "text": {
        "kind": "i18n",
        "key": "desk.launchpad.studio",
        "fallback": "Studio"
      },
      "metadata": {
        "graphqlField": "studio",
        "graphqlType": "String!"
      },
      "style": {
        "fg": {
          "token": "semantic.desk.button"
        }
      },
      "actions": [
        "launchpad.studio"
      ]
    },
    {
      "id": "desk.launchpad.settings",
      "kind": "text",
      "component": "DeskLaunchpad",
      "parentId": "desk.launchpad.root",
      "layout": {
        "x": 2,
        "y": 9
      },
      "text": {
        "kind": "i18n",
        "key": "desk.launchpad.settings",
        "fallback": "Settings"
      },
      "metadata": {
        "graphqlField": "settings",
        "graphqlType": "String!"
      },
      "style": {
        "fg": {
          "token": "semantic.desk.button"
        }
      },
      "actions": [
        "launchpad.settings"
      ]
    }
  ],
  "bindings": [],
  "actions": [
    {
      "id": "launchpad.compose",
      "command": "launchpad.compose",
      "keybindings": [
        "i"
      ],
      "label": {
        "kind": "i18n",
        "key": "desk.launchpad.compose",
        "fallback": "Compose"
      },
      "targetNodeId": "desk.launchpad.compose"
    },
    {
      "id": "launchpad.files",
      "command": "launchpad.files",
      "keybindings": [
        "f9"
      ],
      "label": {
        "kind": "i18n",
        "key": "desk.launchpad.files",
        "fallback": "Project files"
      },
      "targetNodeId": "desk.launchpad.files"
    },
    {
      "id": "launchpad.studio",
      "command": "launchpad.studio",
      "keybindings": [
        "f8"
      ],
      "label": {
        "kind": "i18n",
        "key": "desk.launchpad.studio",
        "fallback": "Studio"
      },
      "targetNodeId": "desk.launchpad.studio"
    },
    {
      "id": "launchpad.settings",
      "command": "launchpad.settings",
      "keybindings": [
        "f2"
      ],
      "label": {
        "kind": "i18n",
        "key": "desk.launchpad.settings",
        "fallback": "Settings"
      },
      "targetNodeId": "desk.launchpad.settings"
    }
  ],
  "tokenUses": [
    {
      "nodeId": "desk.launchpad.title",
      "slot": "fg",
      "token": "semantic.desk.title"
    },
    {
      "nodeId": "desk.launchpad.compose",
      "slot": "fg",
      "token": "semantic.desk.button"
    },
    {
      "nodeId": "desk.launchpad.files",
      "slot": "fg",
      "token": "semantic.desk.button"
    },
    {
      "nodeId": "desk.launchpad.studio",
      "slot": "fg",
      "token": "semantic.desk.button"
    },
    {
      "nodeId": "desk.launchpad.settings",
      "slot": "fg",
      "token": "semantic.desk.button"
    }
  ],
  "i18nUses": [
    {
      "nodeId": "desk.launchpad.title",
      "key": "desk.launchpad.title"
    },
    {
      "nodeId": "desk.launchpad.compose",
      "key": "desk.launchpad.compose"
    },
    {
      "actionId": "launchpad.compose",
      "key": "desk.launchpad.compose"
    },
    {
      "nodeId": "desk.launchpad.files",
      "key": "desk.launchpad.files"
    },
    {
      "actionId": "launchpad.files",
      "key": "desk.launchpad.files"
    },
    {
      "nodeId": "desk.launchpad.studio",
      "key": "desk.launchpad.studio"
    },
    {
      "actionId": "launchpad.studio",
      "key": "desk.launchpad.studio"
    },
    {
      "nodeId": "desk.launchpad.settings",
      "key": "desk.launchpad.settings"
    },
    {
      "actionId": "launchpad.settings",
      "key": "desk.launchpad.settings"
    }
  ],
  "sourceMap": [
    {
      "nodeId": "desk.launchpad.title",
      "source": "src/ui/launchpad.graphql#type.DeskLaunchpad.field.title"
    },
    {
      "nodeId": "desk.launchpad.compose",
      "source": "src/ui/launchpad.graphql#type.DeskLaunchpad.field.compose"
    },
    {
      "nodeId": "desk.launchpad.files",
      "source": "src/ui/launchpad.graphql#type.DeskLaunchpad.field.files"
    },
    {
      "nodeId": "desk.launchpad.studio",
      "source": "src/ui/launchpad.graphql#type.DeskLaunchpad.field.studio"
    },
    {
      "nodeId": "desk.launchpad.settings",
      "source": "src/ui/launchpad.graphql#type.DeskLaunchpad.field.settings"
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
