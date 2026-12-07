#define _GNU_SOURCE

/* Process checkpointed by the contained end-to-end tests. */

#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <unistd.h>

#define TEST_FILE_SIZE 64

static int target_fd = -1;

static void fail(const char *what)
{
	perror(what);
	exit(EXIT_FAILURE);
}

static void write_after_restore(int signo)
{
	static const char marker[] = "CRIU_E2E_REOPENED_BY_RESTORED_UID\n";
	ssize_t ret;

	(void)signo;
	if (lseek(target_fd, 0, SEEK_SET) < 0)
		_exit(10);
	ret = write(target_fd, marker, sizeof(marker) - 1);
	if (ret != (ssize_t)(sizeof(marker) - 1))
		_exit(11);
	if (fsync(target_fd) < 0)
		_exit(12);
	_exit(0);
}

static int initialize_file(const char *path, const char *label)
{
	char contents[TEST_FILE_SIZE];
	size_t label_len = strlen(label);
	int fd;

	if (label_len > sizeof(contents) - 2) {
		fprintf(stderr, "label is too long\n");
		return EXIT_FAILURE;
	}

	memset(contents, '.', sizeof(contents));
	memcpy(contents, label, label_len);
	contents[sizeof(contents) - 1] = '\n';

	fd = open(path, O_WRONLY | O_CREAT | O_TRUNC, 0600);
	if (fd < 0)
		fail("open init file");
	if (fchmod(fd, 0600) < 0)
		fail("fchmod init file");
	if (write(fd, contents, sizeof(contents)) != (ssize_t)sizeof(contents))
		fail("write init file");
	if (close(fd) < 0)
		fail("close init file");

	printf("initialized %s as uid=%ld, size=%d, mode=0600\n",
	       path, (long)geteuid(), TEST_FILE_SIZE);
	return EXIT_SUCCESS;
}

int main(int argc, char **argv)
{
	struct sigaction action = {
		.sa_handler = write_after_restore,
	};
	struct stat st;

	if (argc == 4 && strcmp(argv[1], "--init") == 0)
		return initialize_file(argv[2], argv[3]);

	if (argc != 2) {
		fprintf(stderr, "usage: %s FILE\n"
				"       %s --init FILE LABEL\n",
			argv[0], argv[0]);
		return EXIT_FAILURE;
	}

	target_fd = open(argv[1], O_RDWR);
	if (target_fd < 0)
		fail("open target");
	if (fstat(target_fd, &st) < 0)
		fail("fstat target");
	if (st.st_size != TEST_FILE_SIZE) {
		fprintf(stderr, "%s must be exactly %d bytes\n",
			argv[1], TEST_FILE_SIZE);
		return EXIT_FAILURE;
	}

	sigemptyset(&action.sa_mask);
	if (sigaction(SIGUSR1, &action, NULL) < 0)
		fail("sigaction");

	printf("holder pid=%ld uid=%ld fd=%d path=%s\n",
	       (long)getpid(), (long)geteuid(), target_fd, argv[1]);
	fflush(stdout);

	for (;;)
		pause();
}
