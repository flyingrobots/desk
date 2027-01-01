// Generated from inspector.graphql by npm run compile:ui.
import type { UiSceneIr } from '@flyingrobots/bijou';

export const inspectorScene = {
  "irVersion": "ui-scene-ir/1",
  "id": "desk.inspector",
  "sourceHash": "sha256:25d09ca04b8ef5aca80e5cc95d21ddeac98f1607ef2790cb335556e4e62edcb2",
  "rootNodeId": "desk.inspector.root",
  "nodes": [
    {
      "id": "desk.inspector.root",
      "kind": "group",
      "component": "RevisionInspector",
      "children": [
        "desk.inspector.heading",
        "desk.inspector.path",
        "desk.inspector.detail",
        "desk.inspector.commit",
        "desk.inspector.content",
        "desk.inspector.lineage",
        "desk.inspector.parent",
        "desk.inspector.child"
      ],
      "metadata": {
        "artifactVersion": "bijou-block/1",
        "sourceTypeName": "DeskInspector"
      }
    },
    {
      "id": "desk.inspector.heading",
      "kind": "text",
      "component": "RevisionInspector",
      "parentId": "desk.inspector.root",
      "layout": {
        "x": 2,
        "y": 1
      },
      "text": {
        "kind": "i18n",
        "key": "desk.inspector.heading",
        "fallback": "REVISION HISTORY"
      },
      "metadata": {
        "graphqlField": "heading",
        "graphqlType": "String!"
      },
      "style": {
        "fg": {
          "token": "semantic.inspector.accent"
        }
      }
    },
    {
      "id": "desk.inspector.path",
      "kind": "text",
      "component": "RevisionInspector",
      "parentId": "desk.inspector.root",
      "layout": {
        "x": 2,
        "y": 3
      },
      "text": {
        "kind": "i18n",
        "key": "desk.inspector.path",
        "fallback": ""
      },
      "metadata": {
        "graphqlField": "path",
        "graphqlType": "String!"
      },
      "style": {
        "fg": {
          "token": "semantic.inspector.title"
        }
      }
    },
    {
      "id": "desk.inspector.detail",
      "kind": "text",
      "component": "RevisionInspector",
      "parentId": "desk.inspector.root",
      "layout": {
        "x": 2,
        "y": 4
      },
      "text": {
        "kind": "i18n",
        "key": "desk.inspector.detail",
        "fallback": ""
      },
      "metadata": {
        "graphqlField": "detail",
        "graphqlType": "String!"
      },
      "style": {
        "fg": {
          "token": "semantic.inspector.muted"
        }
      }
    },
    {
      "id": "desk.inspector.commit",
      "kind": "text",
      "component": "RevisionInspector",
      "parentId": "desk.inspector.root",
      "layout": {
        "x": 2,
        "y": 6
      },
      "text": {
        "kind": "i18n",
        "key": "desk.inspector.commit",
        "fallback": ""
      },
      "metadata": {
        "graphqlField": "commit",
        "graphqlType": "String!"
      },
      "style": {
        "fg": {
          "token": "semantic.inspector.body"
        }
      }
    },
    {
      "id": "desk.inspector.content",
      "kind": "text",
      "component": "RevisionInspector",
      "parentId": "desk.inspector.root",
      "layout": {
        "x": 2,
        "y": 7
      },
      "text": {
        "kind": "i18n",
        "key": "desk.inspector.content",
        "fallback": ""
      },
      "metadata": {
        "graphqlField": "content",
        "graphqlType": "String!"
      },
      "style": {
        "fg": {
          "token": "semantic.inspector.body"
        }
      }
    },
    {
      "id": "desk.inspector.lineage",
      "kind": "text",
      "component": "RevisionInspector",
      "parentId": "desk.inspector.root",
      "layout": {
        "x": 2,
        "y": 9
      },
      "text": {
        "kind": "i18n",
        "key": "desk.inspector.lineage",
        "fallback": ""
      },
      "metadata": {
        "graphqlField": "lineage",
        "graphqlType": "String!"
      },
      "style": {
        "fg": {
          "token": "semantic.inspector.accent"
        }
      }
    },
    {
      "id": "desk.inspector.parent",
      "kind": "text",
      "component": "RevisionInspector",
      "parentId": "desk.inspector.root",
      "layout": {
        "x": 2,
        "y": 11
      },
      "text": {
        "kind": "i18n",
        "key": "desk.inspector.parent",
        "fallback": "Older"
      },
      "metadata": {
        "graphqlField": "parent",
        "graphqlType": "String!"
      },
      "style": {
        "fg": {
          "token": "semantic.inspector.button"
        }
      },
      "actions": [
        "inspect.parent"
      ]
    },
    {
      "id": "desk.inspector.child",
      "kind": "text",
      "component": "RevisionInspector",
      "parentId": "desk.inspector.root",
      "layout": {
        "x": 16,
        "y": 11
      },
      "text": {
        "kind": "i18n",
        "key": "desk.inspector.child",
        "fallback": "Newer"
      },
      "metadata": {
        "graphqlField": "child",
        "graphqlType": "String!"
      },
      "style": {
        "fg": {
          "token": "semantic.inspector.button"
        }
      },
      "actions": [
        "inspect.child"
      ]
    }
  ],
  "bindings": [
    {
      "id": "desk.inspector.path.value",
      "targetNodeId": "desk.inspector.path",
      "targetProperty": "text",
      "source": {
        "kind": "state",
        "path": "path"
      }
    },
    {
      "id": "desk.inspector.detail.value",
      "targetNodeId": "desk.inspector.detail",
      "targetProperty": "text",
      "source": {
        "kind": "state",
        "path": "detail"
      }
    },
    {
      "id": "desk.inspector.commit.value",
      "targetNodeId": "desk.inspector.commit",
      "targetProperty": "text",
      "source": {
        "kind": "state",
        "path": "commit"
      }
    },
    {
      "id": "desk.inspector.content.value",
      "targetNodeId": "desk.inspector.content",
      "targetProperty": "text",
      "source": {
        "kind": "state",
        "path": "content"
      }
    },
    {
      "id": "desk.inspector.lineage.value",
      "targetNodeId": "desk.inspector.lineage",
      "targetProperty": "text",
      "source": {
        "kind": "state",
        "path": "lineage"
      }
    }
  ],
  "actions": [
    {
      "id": "inspect.parent",
      "command": "inspect.parent",
      "keybindings": [
        "["
      ],
      "label": {
        "kind": "i18n",
        "key": "desk.inspector.parent",
        "fallback": "Older"
      },
      "targetNodeId": "desk.inspector.parent"
    },
    {
      "id": "inspect.child",
      "command": "inspect.child",
      "keybindings": [
        "]"
      ],
      "label": {
        "kind": "i18n",
        "key": "desk.inspector.child",
        "fallback": "Newer"
      },
      "targetNodeId": "desk.inspector.child"
    }
  ],
  "tokenUses": [
    {
      "nodeId": "desk.inspector.heading",
      "slot": "fg",
      "token": "semantic.inspector.accent"
    },
    {
      "nodeId": "desk.inspector.path",
      "slot": "fg",
      "token": "semantic.inspector.title"
    },
    {
      "nodeId": "desk.inspector.detail",
      "slot": "fg",
      "token": "semantic.inspector.muted"
    },
    {
      "nodeId": "desk.inspector.commit",
      "slot": "fg",
      "token": "semantic.inspector.body"
    },
    {
      "nodeId": "desk.inspector.content",
      "slot": "fg",
      "token": "semantic.inspector.body"
    },
    {
      "nodeId": "desk.inspector.lineage",
      "slot": "fg",
      "token": "semantic.inspector.accent"
    },
    {
      "nodeId": "desk.inspector.parent",
      "slot": "fg",
      "token": "semantic.inspector.button"
    },
    {
      "nodeId": "desk.inspector.child",
      "slot": "fg",
      "token": "semantic.inspector.button"
    }
  ],
  "i18nUses": [
    {
      "nodeId": "desk.inspector.heading",
      "key": "desk.inspector.heading"
    },
    {
      "nodeId": "desk.inspector.path",
      "key": "desk.inspector.path"
    },
    {
      "nodeId": "desk.inspector.detail",
      "key": "desk.inspector.detail"
    },
    {
      "nodeId": "desk.inspector.commit",
      "key": "desk.inspector.commit"
    },
    {
      "nodeId": "desk.inspector.content",
      "key": "desk.inspector.content"
    },
    {
      "nodeId": "desk.inspector.lineage",
      "key": "desk.inspector.lineage"
    },
    {
      "nodeId": "desk.inspector.parent",
      "key": "desk.inspector.parent"
    },
    {
      "actionId": "inspect.parent",
      "key": "desk.inspector.parent"
    },
    {
      "nodeId": "desk.inspector.child",
      "key": "desk.inspector.child"
    },
    {
      "actionId": "inspect.child",
      "key": "desk.inspector.child"
    }
  ],
  "sourceMap": [
    {
      "nodeId": "desk.inspector.heading",
      "source": "src/ui/inspector.graphql#type.DeskInspector.field.heading"
    },
    {
      "nodeId": "desk.inspector.path",
      "source": "src/ui/inspector.graphql#type.DeskInspector.field.path"
    },
    {
      "nodeId": "desk.inspector.detail",
      "source": "src/ui/inspector.graphql#type.DeskInspector.field.detail"
    },
    {
      "nodeId": "desk.inspector.commit",
      "source": "src/ui/inspector.graphql#type.DeskInspector.field.commit"
    },
    {
      "nodeId": "desk.inspector.content",
      "source": "src/ui/inspector.graphql#type.DeskInspector.field.content"
    },
    {
      "nodeId": "desk.inspector.lineage",
      "source": "src/ui/inspector.graphql#type.DeskInspector.field.lineage"
    },
    {
      "nodeId": "desk.inspector.parent",
      "source": "src/ui/inspector.graphql#type.DeskInspector.field.parent"
    },
    {
      "nodeId": "desk.inspector.child",
      "source": "src/ui/inspector.graphql#type.DeskInspector.field.child"
    }
  ],
  "targetProfiles": [
    {
      "kind": "bijou-terminal",
      "cols": 64,
      "rows": 13
    }
  ],
  "portability": {
    "level": "portable"
  }
} satisfies UiSceneIr;
