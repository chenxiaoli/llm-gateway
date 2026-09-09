export type ProtocolName = 'openai' | 'anthropic' | 'openai_responses';

export function protocolBadgeVariant(protocol: string): 'green' | 'blue' | 'purple' | 'neutral' {
  switch (protocol) {
    case 'openai':
      return 'blue';
    case 'anthropic':
      return 'purple';
    case 'openai_responses':
      return 'green';
    default:
      return 'neutral';
  }
}
