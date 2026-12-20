<script module lang="ts">
  export type { IconName } from './types';
</script>
<script lang="ts">
  import { Icon } from '@cecepazhar/caui';
  import type { IconName } from './types';
  interface Props { name: IconName; size?: number | string; class?: string }
  let { ...rest }: Props = $props();
</script>

<Icon {...rest} />
