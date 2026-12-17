import { createRecordListBlock } from '../blocks/record-list.js';

export {
  historyKey, historyMouse, historyWidths, initialHistoryPanel, resizeHistory,
  slideHistory, updateHistory, type HistoryPanel,
} from '../blocks/record-list.js';

export function createHistoryRenderer() {
  return createRecordListBlock({
    title: 'Parley-vous History Stream', list: 'Records', empty: 'No records yet',
    missing: 'No shared history found', unavailable: 'Shared history could not be read', loading: 'Reading shared history…',
  });
}
