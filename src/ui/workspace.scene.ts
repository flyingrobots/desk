// Generated from workspace.graphql by npm run compile:ui.
import type { UiSceneIr } from '@flyingrobots/bijou';

export const workspaceScene = {
  "irVersion": "ui-scene-ir/1",
  "id": "desk.workspace",
  "sourceHash": "sha256:fb68acefc7548dca9be6616eca6a661a51b81c51d10e2d3393eb4aa84ee9bdad",
  "rootNodeId": "desk.workspace.root",
  "nodes": [
    {
      "id": "desk.workspace.root",
      "kind": "group",
      "component": "TextEntry",
      "children": [
        "desk.workspace.draft"
      ],
      "metadata": {
        "artifactVersion": "bijou-block/1",
        "sourceTypeName": "DeskWorkspace"
      }
    },
    {
      "id": "desk.workspace.draft",
      "kind": "text",
      "component": "TextEntry",
      "parentId": "desk.workspace.root",
      "layout": {
        "x": 0,
        "y": 0
      },
      "text": {
        "kind": "i18n",
        "key": "desk.workspace.draft",
        "fallback": ""
      },
      "metadata": {
        "graphqlField": "draft",
        "graphqlType": "String!"
      }
    }
  ],
  "bindings": [
    {
      "id": "desk.workspace.draft.value",
      "targetNodeId": "desk.workspace.draft",
      "targetProperty": "text",
      "source": {
        "kind": "state",
        "path": "draft"
      }
    }
  ],
  "actions": [],
  "tokenUses": [],
  "i18nUses": [
    {
      "nodeId": "desk.workspace.draft",
      "key": "desk.workspace.draft"
    }
  ],
  "sourceMap": [
    {
      "nodeId": "desk.workspace.draft",
      "source": "src/ui/workspace.graphql#type.DeskWorkspace.field.draft"
    }
  ],
  "targetProfiles": [
    {
      "kind": "bijou-terminal",
      "cols": 80,
      "rows": 3
    }
  ],
  "portability": {
    "level": "portable"
  }
} satisfies UiSceneIr;
