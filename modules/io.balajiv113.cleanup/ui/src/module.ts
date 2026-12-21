import { defineModule } from '@kromatv/module-sdk';
import { lazy } from 'react';

export default defineModule({
  pages: [
    {
      path: 'library-cleanup',
      component: lazy(() => import('./cleanup-page.component')),
      nav: {
        label: 'nav.cleanup',
        icon: 'puzzle',
        section: 'maintenance',
        requires: 'settings.manage',
      },
    },
  ],
});
